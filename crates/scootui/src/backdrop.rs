//! The frosted backdrop: scootbg's small copy of each output's wallpaper,
//! read once per wallpaper change, blurred once at the app's radius, and
//! painted under a floating surface's translucent fill.
//!
//! **What it shows.** The wallpaper, not the windows: on the CPU tier the
//! rule is to blur once per wallpaper, look or output change and never per
//! frame (`https://linear.app/yackey-labs/issue/YAC-410`), so a card floating
//! over a window shows the frosted wallpaper behind that window. For a
//! surface over bare wallpaper (most of a notification card's life, and the
//! bar's popups) it is exact.
//!
//! **Where it comes from.** scootbg writes one file per output under
//! `$XDG_RUNTIME_DIR/scootbg-NAME.backdrop/` and an `index` naming them
//! (`NAME` from `WAYLAND_DISPLAY`, as for every shell app's socket), each
//! replaced atomically (written beside, renamed over). The format is
//! scootbg's (`crates/scootbg/src/backdrop.rs`, which pins this reader
//! against its writer): a 24-byte header (magic `SCBD`, version 1, the
//! output's logical size, the picture's size) and the picture's opaque
//! `B, G, R, 255` pixels.
//!
//! **Read, not mapped.** A user-writable file mapped into the process
//! kills it with `SIGBUS` if it is ever truncated in place, which is why
//! scootui maps fonts only where nobody but root could do that
//! (`crate::font`, `scootbg_mem::file`). The picture is at most 480 pixels
//! on its long side (506 KiB), so each app reads the output it is on into
//! its heap instead, after checking the file the way a font is checked: a
//! regular file, owned by this user, writable by no one else, in a
//! directory the same is true of. Anything else, and any file whose size
//! is not exactly what its header says, is refused whole; the surface then
//! keeps its flat fill ([`Backdrops::picture`] answers `None`).
//!
//! **Watching.** One inotify fd with two watches: the runtime directory
//! (for the backdrop directory appearing or going, as scootbg starts and
//! stops) and the backdrop directory (for its `index` being renamed into
//! place, which scootbg does after every picture it lists).
//! Nothing else in either directory changes at idle, so an idle app wakes
//! zero times; a wallpaper change wakes it once or twice. Without inotify
//! (a sandbox, the limit reached) the pictures are read once and never
//! refreshed, which is said once on stderr.
//!
//! **Painting** ([`Picture::paint_rounded`]) samples the blurred picture
//! bilinearly under each device pixel of the surface's rectangle, from
//! where that rectangle sits on the output: a moving card shows the
//! wallpaper standing still behind it. It allocates nothing after the
//! first paint of a given width (the per-column weights and the row live
//! in a [`Scratch`] the caller keeps).

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::fs::File;
use std::io::{self, Read};
use std::mem::MaybeUninit;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use rustix::fs::{FileType, Mode, OFlags, fstat, inotify, open};

use crate::blur;
use crate::paint::Canvas;
use crate::region::Rect;

#[cfg(test)]
mod tests;

/// The file's first four bytes.
pub const MAGIC: [u8; 4] = *b"SCBD";
/// The one format version read.
pub const VERSION: u32 = 1;
/// The header's length in bytes.
pub const HEADER: usize = 24;
/// The largest picture side taken (scootbg writes at most 480): past this
/// it is not a backdrop, and the sizes below stay far from overflowing.
pub const MAX_SIDE: u32 = 4096;
/// The largest logical output side taken.
pub const MAX_LOGICAL: u32 = 1 << 20;
/// The largest index read, in bytes: a line per output.
const MAX_INDEX: u64 = 64 * 1024;
/// The most outputs an index lists that are taken.
const MAX_OUTPUTS: usize = 64;

/// One output's backdrop: the picture, blurred at the app's radius, and
/// the output size it covers.
#[derive(Clone, PartialEq, Eq)]
pub struct Picture {
    logical: (u32, u32),
    dims: (u32, u32),
    /// `B, G, R, 255`, rows packed.
    pixels: Box<[u8]>,
}

impl fmt::Debug for Picture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Picture")
            .field("logical", &self.logical)
            .field("dims", &self.dims)
            .finish_non_exhaustive()
    }
}

/// Where a canvas sits on its output: the logical position of the canvas's
/// top-left corner (negative or past the output while a surface slides in
/// from off screen), and the canvas's device pixels per logical pixel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
}

/// A surface's fill mixed into the backdrop as it is painted: a vertical
/// gradient from `top` (the rectangle's first row) to `bottom`, at `alpha`
/// out of 255 over the blurred picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tint {
    pub top: crate::color::Color,
    pub bottom: crate::color::Color,
    pub alpha: u8,
}

/// The paint's reusable buffers: the per-column sample positions and one
/// row of pixels. Kept by the caller across paints so a warm paint
/// allocates nothing.
#[derive(Debug, Default)]
pub struct Scratch {
    /// Per column: the byte offset of the left sample, of the right one,
    /// and the right one's weight out of 256.
    columns: Vec<(u32, u32, u32)>,
    /// Two picture rows stretched across the rectangle, scaled by 256,
    /// four lanes a pixel (B, G, R, 0).
    upper: Vec<u16>,
    lower: Vec<u16>,
    row: Vec<u8>,
}

impl Picture {
    /// Reads a file's bytes: `None` unless the header is a version-1
    /// backdrop's, every size in range, and the pixels exactly as long as
    /// the header says. Copies the pixels.
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let header = bytes.get(..HEADER)?;
        let field = |at: usize| {
            header
                .get(at..at + 4)
                .and_then(|b| <[u8; 4]>::try_from(b).ok())
                .map(u32::from_le_bytes)
        };
        if header.get(..4)? != MAGIC || field(4)? != VERSION {
            return None;
        }
        let logical = (field(8)?, field(12)?);
        let dims = (field(16)?, field(20)?);
        let side_ok = |side: u32, max: u32| (1..=max).contains(&side);
        if !(side_ok(logical.0, MAX_LOGICAL)
            && side_ok(logical.1, MAX_LOGICAL)
            && side_ok(dims.0, MAX_SIDE)
            && side_ok(dims.1, MAX_SIDE))
        {
            return None;
        }
        // At most 4096² × 4: no overflow on any target this runs on.
        let len = dims.0 as usize * dims.1 as usize * 4;
        let pixels = bytes.get(HEADER..)?;
        if pixels.len() != len {
            return None;
        }
        Some(Self {
            logical,
            dims,
            pixels: pixels.into(),
        })
    }

    /// The output's logical size the picture covers.
    pub fn logical(&self) -> (u32, u32) {
        self.logical
    }

    /// The picture's size in pixels.
    pub fn dims(&self) -> (u32, u32) {
        self.dims
    }

    /// Blurs the picture in place as a Gaussian of standard deviation
    /// `sigma` logical pixels would (three box passes, the lock blur's
    /// recipe), measured on the output: on the picture that is
    /// `sigma × width / logical width` of its own pixels. Once per change,
    /// never per frame.
    pub fn blur(&mut self, sigma: u32) {
        let small = u64::from(sigma) * u64::from(self.dims.0) / u64::from(self.logical.0.max(1));
        // Three passes of radius `r` give a deviation of about `r + 0.5`.
        let radius = u32::try_from(small)
            .unwrap_or(u32::MAX)
            .min(blur::MAX_RADIUS);
        blur::boxes(&mut self.pixels, self.dims, radius as usize);
    }

    /// Paints the picture under the rounded rectangle `rect` of `canvas`
    /// (device pixels; corners of `radius` device pixels, anti-aliased):
    /// each pixel the bilinear sample of the picture at the point of the
    /// output under it, given where the canvas sits (`place`), with `tint`
    /// (a surface's fill at its alpha) mixed over it in the same pass.
    /// Points off the output take the nearest edge's color. Allocates
    /// nothing once `scratch` has held a rectangle this wide.
    pub fn paint_rounded(
        &self,
        canvas: &mut Canvas<'_>,
        rect: Rect,
        radius: u32,
        place: Place,
        tint: Option<Tint>,
        scratch: &mut Scratch,
    ) {
        let x_end = rect.x.saturating_add(rect.width).min(canvas.width());
        let y_end = rect.y.saturating_add(rect.height).min(canvas.height());
        if rect.x >= x_end || rect.y >= y_end || place.scale.is_nan() || place.scale <= 0.0 {
            return;
        }
        let (w, h) = (self.dims.0, self.dims.1);
        // Picture pixels per device pixel, on each axis.
        let step_x = w as f32 / (self.logical.0 as f32 * place.scale);
        let step_y = h as f32 / (self.logical.1 as f32 * place.scale);
        let origin_x = place.x * w as f32 / self.logical.0 as f32;
        let origin_y = place.y * h as f32 / self.logical.1 as f32;
        let width = (x_end - rect.x) as usize;
        scratch.columns.clear();
        for x in rect.x..x_end {
            let (left, right, weight) = sample(origin_x + (x as f32 + 0.5) * step_x, w);
            scratch.columns.push((left * 4, right * 4, weight));
        }
        scratch.row.resize(width * 4, 0);
        scratch.upper.resize(width * 4, 0);
        scratch.lower.resize(width * 4, 0);
        // Separable: each picture row the rectangle reads is stretched
        // across once (a picture row serves several device rows, four at
        // 1080p and scale 1), and each device row is the vertical blend of
        // two stretched rows: three multiply-adds a pixel.
        let mut held: (Option<u32>, Option<u32>) = (None, None);
        for y in rect.y..y_end {
            let (top, bottom, down) = sample(origin_y + (y as f32 + 0.5) * step_y, h);
            if held.0 != Some(top) {
                if held.1 == Some(top) {
                    std::mem::swap(&mut scratch.upper, &mut scratch.lower);
                    held.1 = None;
                } else if !self.stretch(top, &scratch.columns, &mut scratch.upper) {
                    return;
                }
                held.0 = Some(top);
            }
            if held.1 != Some(bottom) {
                if !self.stretch(bottom, &scratch.columns, &mut scratch.lower) {
                    return;
                }
                held.1 = Some(bottom);
            }
            // The fill at this row, premultiplied by its alpha (as value ×
            // 256), and the backdrop's share under it (out of 65536).
            let (ink, stay) = match tint {
                Some(tint) => {
                    let color =
                        crate::paint::row_color(tint.top, tint.bottom, y - rect.y, rect.height);
                    let alpha = u32::from(tint.alpha);
                    let ink = |c: u8| (u32::from(c) * alpha * 256 + 127) / 255;
                    let stay = ((255 - alpha) * 65_536 + 127) / 255;
                    ([ink(color.b), ink(color.g), ink(color.r), 255 << 8], stay)
                }
                None => ([0, 0, 0, 255 << 8], 65_536),
            };
            // The two rows' weights with the backdrop's share folded in,
            // out of 65536: `upper·top + lower·bottom` is then the
            // backdrop under the fill, as value × 256 × 65536, at most
            // 255 · 256 · 65536 < 2^32.
            let top_weight = ((256 - down) * stay) >> 8;
            let bottom_weight = (down * stay) >> 8;
            // Four lanes a pixel (the fourth is the alpha: the stretched
            // rows carry 0 there and the ink 255), so the loop vectorizes.
            for ((out, upper), lower) in scratch
                .row
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(scratch.upper.as_chunks::<4>().0)
                .zip(scratch.lower.as_chunks::<4>().0)
            {
                for lane in 0..4 {
                    let under = (u32::from(upper[lane]) * top_weight
                        + u32::from(lower[lane]) * bottom_weight)
                        >> 16;
                    out[lane] = ((under + ink[lane] + 128) >> 8).min(255) as u8;
                }
            }
            canvas.lay_row_rounded(rect, radius, y, &scratch.row);
        }
    }

    /// Picture row `row` stretched across `columns` into `out`: per
    /// column, the horizontal blend of its two samples, scaled by 256.
    /// `false` (nothing written) for a row past the picture, which the
    /// clamped sampling never asks for.
    fn stretch(&self, row: u32, columns: &[(u32, u32, u32)], out: &mut [u16]) -> bool {
        let stride = self.dims.0 as usize * 4;
        let Some(line) = self
            .pixels
            .get(row as usize * stride..(row as usize + 1) * stride)
        else {
            return false;
        };
        for (slot, &(left, right, across)) in out.as_chunks_mut::<4>().0.iter_mut().zip(columns) {
            let (Some(l), Some(r)) = (
                line.get(left as usize..left as usize + 3),
                line.get(right as usize..right as usize + 3),
            ) else {
                return false;
            };
            // Each at most 255 × 256: a u16. `l` and `r` are three bytes
            // each (the `get` above), so the indices are in range.
            for channel in 0..3 {
                slot[channel] = lerp(l[channel], r[channel], across) as u16;
            }
            slot[3] = 0;
        }
        true
    }

    /// The color at the picture's center, for tests and a quick check.
    #[cfg(test)]
    pub fn center(&self) -> [u8; 4] {
        let at =
            ((self.dims.1 / 2) as usize * self.dims.0 as usize + (self.dims.0 / 2) as usize) * 4;
        let mut out = [0; 4];
        out.copy_from_slice(&self.pixels[at..at + 4]);
        out
    }
}

/// The two neighbors of the sample at `at` (picture pixels, the first
/// pixel's center at 0.5) along a side `len` pixels long, clamped to it,
/// and the second's weight out of 256.
fn sample(at: f32, len: u32) -> (u32, u32, u32) {
    let last = len.saturating_sub(1) as f32;
    let at = (at - 0.5).clamp(0.0, last);
    let first = at.floor();
    // `first` is in `0..=last`, a pixel index under 4096.
    let index = first as u32;
    let weight = ((at - first) * 256.0) as u32;
    (
        index,
        (index + 1).min(len.saturating_sub(1)),
        weight.min(256),
    )
}

/// `a` toward `b` by `weight` out of 256, scaled by 256.
fn lerp(a: u8, b: u8, weight: u32) -> u32 {
    u32::from(a) * (256 - weight) + u32::from(b) * weight
}

/// The backdrops of every output, as scootbg publishes them, read lazily:
/// an output's picture is read and blurred the first time it is asked for
/// after a change, and only then.
pub struct Backdrops {
    /// The runtime directory, and the backdrop directory's name in it.
    parent: PathBuf,
    name: OsString,
    /// The blur's deviation, in logical pixels.
    sigma: u32,
    watch: Option<Watch>,
    /// The index as last read: one entry per output.
    entries: Vec<Entry>,
    /// The index must be read again before the next answer.
    stale: bool,
}

struct Entry {
    output: String,
    file: PathBuf,
    /// `None` until asked for; `Some(None)` when it could not be used.
    picture: Option<Option<Picture>>,
}

impl fmt::Debug for Backdrops {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Backdrops")
            .field("dir", &self.dir())
            .field("sigma", &self.sigma)
            .field("watching", &self.watch.is_some())
            .field("outputs", &self.entries.len())
            .finish()
    }
}

/// The backdrop directory's name for `WAYLAND_DISPLAY` `display`:
/// `scootbg-NAME.backdrop`, `NAME` sanitized as scootbg sanitizes it.
pub fn dir_name(display: Option<&OsStr>) -> Option<OsString> {
    let name = crate::control::paths::display_name(display).ok()?;
    Some(OsString::from(format!("scootbg-{name}.backdrop")))
}

impl Backdrops {
    /// The backdrops for this session (`XDG_RUNTIME_DIR` and
    /// `WAYLAND_DISPLAY`), blurred by `sigma` logical pixels. `None`
    /// without an absolute runtime directory or a usable display name.
    pub fn from_env(sigma: u32) -> Option<Self> {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty())?;
        let parent = PathBuf::from(runtime);
        if !parent.is_absolute() {
            return None;
        }
        let name = dir_name(std::env::var_os("WAYLAND_DISPLAY").as_deref())?;
        Some(Self::at(parent, name, sigma))
    }

    /// The backdrops in `parent/name`, blurred by `sigma` logical pixels:
    /// starts watching both directories.
    pub fn at(parent: PathBuf, name: OsString, sigma: u32) -> Self {
        let mut backdrops = Self {
            parent,
            name,
            sigma,
            watch: None,
            entries: Vec::new(),
            stale: true,
        };
        backdrops.watch = Watch::new(&backdrops.parent);
        if let Some(watch) = backdrops.watch.as_mut() {
            watch.follow(&backdrops.parent.join(&backdrops.name));
        }
        backdrops
    }

    fn dir(&self) -> PathBuf {
        self.parent.join(&self.name)
    }

    /// The fd to poll for readability: readable only when a backdrop
    /// changed (or the directory came or went). `None` without inotify.
    pub fn fd(&self) -> Option<BorrowedFd<'_>> {
        self.watch.as_ref().map(|watch| watch.fd.as_fd())
    }

    /// Reads what the fd says, without blocking: returns whether the
    /// backdrops changed (the caller then repaints what shows one).
    pub fn service(&mut self) -> bool {
        let dir = self.dir();
        let Some(watch) = self.watch.as_mut() else {
            return false;
        };
        if watch.drain(&self.name, &dir) {
            self.stale = true;
            self.entries.clear();
            return true;
        }
        false
    }

    /// Changes the blur: every picture is read again when next asked for.
    pub fn set_sigma(&mut self, sigma: u32) {
        if sigma != self.sigma {
            self.sigma = sigma;
            self.stale = true;
            self.entries.clear();
        }
    }

    /// Drops every picture read (a surface that hid): the next ask reads
    /// it again. The watch stays.
    pub fn release(&mut self) {
        self.entries.clear();
        self.stale = true;
    }

    /// Whether any picture is held in memory.
    pub fn holds(&self) -> bool {
        self.entries
            .iter()
            .any(|e| matches!(e.picture, Some(Some(_))))
    }

    /// `output`'s backdrop, read and blurred now if it was not yet.
    /// `None` when scootbg publishes none for it (not running, a cleared
    /// wallpaper, an output it cannot name) or the file cannot be used.
    pub fn picture(&mut self, output: &str) -> Option<&Picture> {
        if self.stale {
            self.stale = false;
            self.entries = read_index(&self.dir());
        }
        let sigma = self.sigma;
        let entry = self.entries.iter_mut().find(|e| e.output == output)?;
        if entry.picture.is_none() {
            let mut picture = read_picture(&entry.file);
            if let Some(picture) = picture.as_mut() {
                picture.blur(sigma);
            }
            entry.picture = Some(picture);
        }
        entry.picture.as_ref()?.as_ref()
    }
}

/// The index of `dir`, if it is a directory this user owns and no one
/// else can write, holding a usable index. Lines naming a file outside
/// `dir`, or not a plain `output-N.bgra`, are skipped.
fn read_index(dir: &Path) -> Vec<Entry> {
    if !private_dir(dir) {
        return Vec::new();
    }
    let Some(bytes) = read_checked(&dir.join("index"), MAX_INDEX) else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    for line in bytes.split(|&b| b == b'\n') {
        if entries.len() == MAX_OUTPUTS {
            break;
        }
        let Some(tab) = line.iter().position(|&b| b == b'\t') else {
            continue;
        };
        let (name, file) = (&line[..tab], Path::new(OsStr::from_bytes(&line[tab + 1..])));
        let Ok(name) = std::str::from_utf8(name) else {
            continue;
        };
        let plain = file.parent() == Some(dir)
            && file
                .file_name()
                .and_then(OsStr::to_str)
                .and_then(|f| f.strip_prefix("output-"))
                .and_then(|f| f.strip_suffix(".bgra"))
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        if name.is_empty() || !plain {
            continue;
        }
        entries.push(Entry {
            output: name.to_owned(),
            file: file.to_path_buf(),
            picture: None,
        });
    }
    entries
}

/// One output's picture, unblurred, if the file is usable.
fn read_picture(file: &Path) -> Option<Picture> {
    let max = (HEADER + MAX_SIDE as usize * MAX_SIDE as usize * 4) as u64;
    Picture::parse(&read_checked(file, max)?)
}

/// Whether `dir` is a real directory (not a link) owned by this user that
/// no one else can write.
fn private_dir(dir: &Path) -> bool {
    let Ok(fd) = open(
        dir,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    ) else {
        return false;
    };
    fstat(&fd).is_ok_and(|stat| owned_private(stat.st_uid, stat.st_mode))
}

/// Owned by this user and writable by no one else.
fn owned_private(uid: u32, mode: u32) -> bool {
    uid == rustix::process::getuid().as_raw() && mode & 0o022 == 0
}

/// The whole of `path`, at most `max` bytes: a regular file (no link
/// followed, never a FIFO or a device), owned by this user, writable by no
/// one else. Read through the fd that was checked, so a rename between the
/// check and the read cannot swap the file.
fn read_checked(path: &Path, max: u64) -> Option<Vec<u8>> {
    let fd = open(
        path,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .ok()?;
    let stat = fstat(&fd).ok()?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile
        || !owned_private(stat.st_uid, stat.st_mode)
    {
        return None;
    }
    let size = u64::try_from(stat.st_size).ok()?;
    if size > max {
        return None;
    }
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(usize::try_from(size).ok()?).ok()?;
    // One more byte than the size said: a file that grew is refused by the
    // parse rather than read without a bound.
    File::from(fd).take(size + 1).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// The inotify fd and its two watches.
struct Watch {
    fd: OwnedFd,
    /// The backdrop directory's watch, while it exists.
    dir: Option<i32>,
}

impl Watch {
    /// Watches `parent` for the backdrop directory coming and going.
    /// `None` (said once) without inotify.
    fn new(parent: &Path) -> Option<Self> {
        let made = inotify::init(inotify::CreateFlags::CLOEXEC | inotify::CreateFlags::NONBLOCK)
            .and_then(|fd| {
                inotify::add_watch(
                    &fd,
                    parent,
                    inotify::WatchFlags::CREATE
                        | inotify::WatchFlags::DELETE
                        | inotify::WatchFlags::MOVED_TO
                        | inotify::WatchFlags::MOVED_FROM
                        | inotify::WatchFlags::ONLYDIR,
                )
                .map(|_| fd)
            });
        match made {
            Ok(fd) => Some(Self { fd, dir: None }),
            Err(error) => {
                eprintln!(
                    "note: cannot watch {} for frosted backdrops: {}; a wallpaper \
                     change reaches the backdrop only on a reload",
                    parent.display(),
                    io::Error::from(error)
                );
                None
            }
        }
    }

    /// Watches the backdrop directory for its index being replaced, if it
    /// exists now.
    fn follow(&mut self, dir: &Path) {
        self.dir = inotify::add_watch(
            &self.fd,
            dir,
            inotify::WatchFlags::MOVED_TO
                | inotify::WatchFlags::DELETE_SELF
                | inotify::WatchFlags::ONLYDIR
                | inotify::WatchFlags::DONT_FOLLOW,
        )
        .ok();
    }

    /// Reads every pending event: whether any concerns the backdrops
    /// (`name` appearing or going in the runtime directory, or anything in
    /// the backdrop directory `dir`). Re-follows the directory when it
    /// comes back.
    fn drain(&mut self, name: &OsStr, dir: &Path) -> bool {
        let mut changed = false;
        let mut refollow = false;
        let mut buffer = [MaybeUninit::<u8>::uninit(); 1024];
        let mut reader = inotify::Reader::new(&self.fd, &mut buffer);
        // Until drained (EAGAIN), or a read the kernel refused: either way
        // nothing more to take now.
        while let Ok(event) = reader.next() {
            let flags = event.events();
            if flags.contains(inotify::ReadFlags::QUEUE_OVERFLOW) {
                changed = true;
                refollow = true;
            } else if Some(event.wd()) == self.dir {
                // Only the index's replacement says a backdrop
                // changed: scootbg renames every picture into
                // place before the index that lists it.
                if flags.intersects(inotify::ReadFlags::DELETE_SELF | inotify::ReadFlags::IGNORED) {
                    changed = true;
                    refollow = true;
                } else if event
                    .file_name()
                    .is_some_and(|file| file.to_bytes() == b"index")
                {
                    changed = true;
                }
            } else if event
                .file_name()
                .is_some_and(|file| OsStr::from_bytes(file.to_bytes()) == name)
            {
                changed = true;
                refollow = true;
            }
        }
        if refollow {
            self.follow(dir);
        }
        changed
    }
}
