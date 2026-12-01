//! The looks' miniatures: each look's wallpaper, sampled small once, and
//! the look's own desktop drawn over it in its palette.
//!
//! **Sampling.** A wallpaper is decoded by `scootbg sample-image PATH --max
//! N`, the one decoder the desktop has (it checks a file exactly as it
//! checks one it shows: byte cap, pixel cap, full decode, EXIF), on a
//! worker thread, never on the loop. Each result is kept in
//! `$XDG_CACHE_HOME/scootlaunch/thumbs/`, keyed by the file's path, size,
//! modification time and `N`, so the next open reads a few hundred
//! kilobytes instead of decoding. Without `scootbg` (or for a file it
//! refuses) the look shows its fill color.
//!
//! **Composing.** [`compose`] draws a look's miniature desktop into a
//! buffer at the device size: the wallpaper (cover-cropped, bilinear),
//! then the bar and the hero workspace's three windows
//! (`lab/src/scene/picker/LookThumb.vue` draws the same shapes). The
//! picker composes each column's once per size or wallpaper and blits it.

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use scootui::color::Color;
use scootui::paint::Canvas;
use scootui::region::Rect;

use super::catalog::PickLook;

#[cfg(test)]
mod tests;

/// The longest edge `sample-image` takes (scootbg's own bound).
pub const MAX_EDGE: u32 = 1024;
/// How long one sampling may take before it is abandoned.
const SAMPLE_TIMEOUT: Duration = Duration::from_secs(8);
/// Cache files kept: past this, the oldest go.
const CACHE_KEEP: usize = 96;

/// A wallpaper sampled small: `rgb` is `width × height × 3` bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sampled {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
}

/// Parses a binary pixel map (`P6`, as `sample-image` writes it): `None`
/// for anything else, a size past `max_edge`, or too few bytes.
pub fn parse_ppm(bytes: &[u8], max_edge: u32) -> Option<Sampled> {
    let mut fields = [0u32; 3];
    let rest = bytes.strip_prefix(b"P6")?;
    let mut at = 0usize;
    for field in &mut fields {
        // Whitespace, then digits.
        while rest.get(at)?.is_ascii_whitespace() {
            at += 1;
        }
        let start = at;
        while rest.get(at).is_some_and(u8::is_ascii_digit) {
            at += 1;
        }
        *field = std::str::from_utf8(rest.get(start..at)?)
            .ok()?
            .parse()
            .ok()?;
    }
    // Exactly one whitespace byte before the pixels.
    if !rest.get(at)?.is_ascii_whitespace() {
        return None;
    }
    at += 1;
    let [width, height, maxval] = fields;
    if width == 0 || height == 0 || width > max_edge || height > max_edge || maxval != 255 {
        return None;
    }
    let len = width as usize * height as usize * 3;
    let rgb = rest.get(at..at.checked_add(len)?)?.to_vec();
    Some(Sampled { width, height, rgb })
}

/// The cache file for `path` sampled at `max`, or `None` when the file
/// cannot be read (it is then sampled uncached, and fails there).
fn cache_file(dir: &Path, path: &Path, max: u32) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt as _;
    use std::os::unix::fs::MetadataExt as _;
    let meta = std::fs::metadata(path).ok()?;
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    };
    feed(path.as_os_str().as_bytes());
    feed(&meta.len().to_le_bytes());
    feed(&meta.mtime().to_le_bytes());
    feed(&meta.mtime_nsec().to_le_bytes());
    feed(&meta.ino().to_le_bytes());
    feed(&max.to_le_bytes());
    Some(dir.join(format!("{hash:016x}.ppm")))
}

/// Reads at most `cap` bytes of `path`, a regular file.
fn read_capped(path: &Path, cap: u64) -> Option<Vec<u8>> {
    let file = std::fs::File::open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(cap).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// The bytes a `max`-edged pixel map can hold, header included.
fn ppm_cap(max: u32) -> u64 {
    u64::from(max) * u64::from(max) * 3 + 64
}

/// Runs `scootbg sample-image PATH --max N`, bounded in time and output.
fn run_sampler(scootbg: &Path, path: &Path, max: u32) -> Option<Vec<u8>> {
    use std::process::{Command, Stdio};
    let mut child = Command::new(scootbg)
        .arg("sample-image")
        .arg(path)
        .arg("--max")
        .arg(max.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let stdout = child.stdout.take()?;
    let cap = ppm_cap(max);
    // The read runs on its own thread so the timeout below holds even
    // against a sampler that stops writing without exiting.
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stdout.take(cap).read_to_end(&mut bytes);
        let _ = tx.send(bytes);
    });
    let bytes = rx.recv_timeout(SAMPLE_TIMEOUT).ok();
    if bytes.is_none() {
        let _ = child.kill();
    }
    let status = child.wait().ok()?;
    status.success().then_some(bytes?)
}

/// Writes `bytes` to `file` through a temporary name, so a reader never
/// sees half of one, and keeps the directory to [`CACHE_KEEP`] files.
fn store(dir: &Path, file: &Path, bytes: &[u8]) {
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let tmp = file.with_extension(format!("tmp.{}", std::process::id()));
    if std::fs::write(&tmp, bytes).is_ok() && std::fs::rename(&tmp, file).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    prune(dir);
}

/// Removes the oldest cache files past [`CACHE_KEEP`].
fn prune(dir: &Path) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = read
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "ppm"))
        .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
        .collect();
    if files.len() <= CACHE_KEEP {
        return;
    }
    files.sort();
    let excess = files.len() - CACHE_KEEP;
    for (_, path) in files.into_iter().take(excess) {
        let _ = std::fs::remove_file(path);
    }
}

/// One sampled wallpaper, as the worker reports it.
#[derive(Debug)]
pub struct Done {
    /// The index of the look whose wallpaper this is.
    pub look: usize,
    pub max: u32,
    pub sampled: Option<Sampled>,
}

/// The worker: takes `(look, path, max)` jobs in order, answers each on
/// the channel and wakes the loop through the pipe. Ends when the job
/// sender is dropped.
pub struct Sampler {
    jobs: mpsc::Sender<(usize, PathBuf, u32)>,
    pub done: mpsc::Receiver<Done>,
    wake: rustix::fd::OwnedFd,
}

impl Sampler {
    pub fn spawn(scootbg: Option<PathBuf>, cache_dir: Option<PathBuf>) -> std::io::Result<Self> {
        let (wake, ping) = rustix::pipe::pipe_with(
            rustix::pipe::PipeFlags::CLOEXEC | rustix::pipe::PipeFlags::NONBLOCK,
        )?;
        let (jobs, inbox) = mpsc::channel::<(usize, PathBuf, u32)>();
        let (outbox, done) = mpsc::channel();
        std::thread::Builder::new()
            .name("thumbs".into())
            .spawn(move || {
                for (look, path, max) in inbox {
                    let file = cache_dir
                        .as_deref()
                        .and_then(|dir| cache_file(dir, &path, max));
                    let cached = file
                        .as_deref()
                        .and_then(|file| read_capped(file, ppm_cap(max)))
                        .and_then(|bytes| parse_ppm(&bytes, max));
                    let sampled = match cached {
                        Some(sampled) => Some(sampled),
                        None => {
                            let bytes = scootbg
                                .as_deref()
                                .and_then(|bin| run_sampler(bin, &path, max));
                            let sampled = bytes.as_deref().and_then(|b| parse_ppm(b, max));
                            if let (Some(bytes), Some(dir), Some(file), Some(_)) =
                                (&bytes, cache_dir.as_deref(), file.as_deref(), &sampled)
                            {
                                store(dir, file, bytes);
                            }
                            sampled
                        }
                    };
                    if outbox.send(Done { look, max, sampled }).is_err() {
                        return;
                    }
                    let _ = rustix::io::write(&ping, &[1]);
                }
            })?;
        Ok(Self { jobs, done, wake })
    }

    /// Queues `path` for look `look` at `max`.
    pub fn request(&self, look: usize, path: PathBuf, max: u32) {
        let _ = self.jobs.send((look, path, max.clamp(1, MAX_EDGE)));
    }

    /// The fd that turns readable when a result is waiting.
    pub fn fd(&self) -> rustix::fd::BorrowedFd<'_> {
        use rustix::fd::AsFd as _;
        self.wake.as_fd()
    }

    /// Empties the wake pipe (call before draining [`Sampler::done`]).
    pub fn drain_wake(&self) {
        let mut buf = [0u8; 64];
        while matches!(rustix::io::read(&self.wake, &mut buf), Ok(n) if n > 0) {}
    }
}

/// The cache directory: `$XDG_CACHE_HOME/scootlaunch/thumbs`, else
/// `~/.cache/scootlaunch/thumbs`.
pub fn cache_dir() -> Option<PathBuf> {
    scoot_look::catalog::cache_home(
        std::env::var_os("XDG_CACHE_HOME").as_deref(),
        std::env::var_os("HOME").as_deref(),
    )
    .map(|dir| dir.join("scootlaunch/thumbs"))
}

/// Fills `dst` (`width × height` BGRA, premultiplied) with `src` scaled to
/// cover it (cropped to the center, bilinear), opaque. A missing source
/// fills with `fill`. Allocates nothing.
pub fn cover(src: Option<&Sampled>, fill: Color, dst: &mut [u8], width: u32, height: u32) {
    let len = width as usize * height as usize * 4;
    let Some(dst) = dst.get_mut(..len) else {
        return;
    };
    let Some(src) = src.filter(|s| {
        s.width > 0 && s.height > 0 && s.rgb.len() >= s.width as usize * s.height as usize * 3
    }) else {
        for px in dst.as_chunks_mut::<4>().0 {
            *px = [fill.b, fill.g, fill.r, 255];
        }
        return;
    };
    if width == 0 || height == 0 {
        return;
    }
    // The scale that covers: the larger of the two ratios.
    let (sw, sh) = (f64::from(src.width), f64::from(src.height));
    let scale = (f64::from(width) / sw).max(f64::from(height) / sh);
    let (ox, oy) = (
        (sw * scale - f64::from(width)) / 2.0,
        (sh * scale - f64::from(height)) / 2.0,
    );
    let at = |x: usize, y: usize| -> [f64; 3] {
        let i = (y * src.width as usize + x) * 3;
        match src.rgb.get(i..i + 3) {
            Some(p) => [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])],
            None => [0.0; 3],
        }
    };
    let (max_x, max_y) = (src.width as usize - 1, src.height as usize - 1);
    for (y, row) in dst.chunks_exact_mut(width as usize * 4).enumerate() {
        let fy = ((y as f64 + 0.5 + oy) / scale - 0.5).clamp(0.0, sh - 1.0);
        let (y0, ty) = (fy.floor() as usize, fy - fy.floor());
        let y1 = (y0 + 1).min(max_y);
        for (x, px) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let fx = ((x as f64 + 0.5 + ox) / scale - 0.5).clamp(0.0, sw - 1.0);
            let (x0, tx) = (fx.floor() as usize, fx - fx.floor());
            let x1 = (x0 + 1).min(max_x);
            let (a, b, c, d) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
            let mut rgb = [0u8; 3];
            for k in 0..3 {
                let top = a[k] + (b[k] - a[k]) * tx;
                let bottom = c[k] + (d[k] - c[k]) * tx;
                rgb[k] = (top + (bottom - top) * ty).round().clamp(0.0, 255.0) as u8;
            }
            *px = [rgb[2], rgb[1], rgb[0], 255];
        }
    }
}

/// `v` logical pixels of a 1920-wide output at the thumbnail's size.
fn at_k(v: f64, k: f64) -> u32 {
    (v * k).round().max(0.0) as u32
}

/// The miniature desktop's rectangles for a `width × height` thumbnail,
/// relative to its top-left: the bar, the terminal, the music player and
/// the browser, as `lab/src/scene/picker/LookThumb.vue` places them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shapes {
    pub gap: u32,
    pub bar: Rect,
    pub term: Rect,
    pub music: Rect,
    pub browser: Rect,
    pub win_radius: u32,
    pub ring: u32,
    pub line: u32,
}

pub fn shapes(look: &PickLook, width: u32, height: u32) -> Shapes {
    let k = f64::from(width) / 1920.0;
    let gap = at_k(12.0 * 1.6, k).max(2);
    let bar_h = at_k(34.0 * 1.4, k).max(4);
    let win_radius = at_k(f64::from(look.radius) * 1.4, k).max(1);
    let ring = at_k(f64::from(look.ring_width) * 1.6, k).max(1);
    let top = gap + bar_h + gap;
    let body = height.saturating_sub(top + gap);
    let span = width.saturating_sub(3 * gap);
    let c1 = (f64::from(span) * 0.27).round() as u32;
    let c2 = (f64::from(span) * 0.33).round() as u32;
    let t = (f64::from(body.saturating_sub(gap)) * 0.58).round() as u32;
    Shapes {
        gap,
        bar: Rect {
            x: gap,
            y: gap,
            width: width.saturating_sub(2 * gap),
            height: bar_h,
        },
        term: Rect {
            x: gap,
            y: top,
            width: c1,
            height: t,
        },
        music: Rect {
            x: gap,
            y: top + t + gap,
            width: c1,
            height: body.saturating_sub(t + gap),
        },
        browser: Rect {
            x: 2 * gap + c1,
            y: top,
            width: c2,
            height: body,
        },
        win_radius,
        ring,
        line: (f64::from(height) / 60.0).round().max(2.0) as u32,
    }
}

/// Draws `look`'s miniature desktop over the wallpaper already in
/// `pixels` (`width × height` BGRA). Allocates nothing.
pub fn chrome(look: &PickLook, pixels: &mut [u8], width: u32, height: u32) {
    let Some(mut canvas) = Canvas::new(pixels, width, height) else {
        return;
    };
    let p = &look.palette;
    let s = shapes(look, width, height);
    let alpha = |opacity: f32| (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    // The bar, a capsule in the background color at the bar's opacity:
    // four workspace pills (the first, active, in the accent) and a clock.
    let bar = s.bar;
    canvas.fill_rounded_gradient(
        bar,
        bar.height / 2,
        p.background,
        p.background,
        alpha(look.bar_opacity),
    );
    let pill_h = (f64::from(bar.height) * 0.34).round().max(1.0) as u32;
    let pill_y = bar.y + (bar.height - pill_h) / 2;
    let mut x = bar.x + (f64::from(bar.height) * 0.4).round() as u32;
    for i in 0..4 {
        let w = if i == 0 {
            (f64::from(bar.height) * 0.9).round() as u32
        } else {
            pill_h
        };
        let (color, a) = if i == 0 {
            (p.accent, 255)
        } else {
            (p.foreground, 89)
        };
        let pill = Rect {
            x,
            y: pill_y,
            width: w,
            height: pill_h,
        };
        canvas.fill_rounded_gradient(pill, pill_h / 2, color, color, a);
        x += w + (f64::from(bar.height) * 0.25).round().max(1.0) as u32;
    }
    let clock_w = (f64::from(bar.height) * 1.6).round() as u32;
    let clock_h = (f64::from(bar.height) * 0.26).round().max(1.0) as u32;
    let clock = Rect {
        x: (bar.x + bar.width)
            .saturating_sub(clock_w + (f64::from(bar.height) * 0.4).round() as u32),
        y: bar.y + (bar.height - clock_h) / 2,
        width: clock_w,
        height: clock_h,
    };
    canvas.fill_rounded_gradient(clock, clock_h / 2, p.foreground, p.foreground, 179);
    // The windows: the terminal (focused, ringed in `focus`), the music
    // player, the browser.
    let window = alpha(look.terminal_opacity.max(0.82));
    let grow = |r: Rect, by: u32| Rect {
        x: r.x.saturating_sub(by),
        y: r.y.saturating_sub(by),
        width: r.width + 2 * by,
        height: r.height + 2 * by,
    };
    canvas.stroke_rounded(
        grow(s.term, s.ring),
        s.win_radius + s.ring,
        s.ring,
        p.focus,
        255,
    );
    canvas.fill_rounded_gradient(s.term, s.win_radius, p.background, p.background, window);
    canvas.fill_rounded_gradient(s.music, s.win_radius, p.background, p.background, window);
    canvas.fill_rounded_gradient(s.browser, s.win_radius, p.surface, p.surface, 255);
    let line = s.line;
    let pad = |r: Rect| (f64::from(r.width) * 0.12).round().max(2.0) as u32;
    // Terminal lines.
    let term_lines = [p.term[2], p.term[0], p.term[4], p.term[1], p.term[3], p.dim];
    let widths = [0.38, 0.64, 0.52, 0.70, 0.30, 0.46];
    let tp = pad(s.term);
    for (i, (color, w)) in term_lines.iter().zip(widths).enumerate() {
        let y = s.term.y + tp + i as u32 * 3 * line;
        if y + line > s.term.y + s.term.height {
            break;
        }
        let r = Rect {
            x: s.term.x + tp,
            y,
            width: (f64::from(s.term.width.saturating_sub(2 * tp)) * w).round() as u32,
            height: line,
        };
        canvas.fill_rounded_gradient(r, line / 2, *color, *color, 230);
    }
    // The music player: cover art in the accent's gradient, two lines.
    let mp = pad(s.music);
    let side = (f64::from(s.music.height) * 0.6).round() as u32;
    let art = Rect {
        x: s.music.x + mp,
        y: s.music.y + s.music.height.saturating_sub(side) / 2,
        width: side,
        height: side,
    };
    canvas.fill_rounded_gradient(art, (s.win_radius / 2).max(1), p.accent, p.hover, 255);
    let text_x = art.x + art.width + mp;
    let text_w = (s.music.x + s.music.width).saturating_sub(text_x + mp);
    for (i, (color, w)) in [(p.foreground, 0.70), (p.dim, 0.45)]
        .into_iter()
        .enumerate()
    {
        let r = Rect {
            x: text_x,
            y: (s.music.y + s.music.height / 2).saturating_sub(2 * line) + i as u32 * 2 * line,
            width: (f64::from(text_w) * w).round() as u32,
            height: line,
        };
        canvas.fill_rounded_gradient(r, line / 2, color, color, 255);
    }
    // The browser: a hero image in the accent, then text lines.
    let bp = pad(s.browser);
    let hero = Rect {
        x: s.browser.x + bp,
        y: s.browser.y + bp,
        width: s.browser.width.saturating_sub(2 * bp),
        height: (f64::from(s.browser.height) * 0.3).round() as u32,
    };
    canvas.fill_rounded_gradient(hero, (s.win_radius / 2).max(1), p.accent, p.accent, 115);
    let widths = [0.60, 0.88, 0.80, 0.84, 0.52];
    for (i, w) in widths.into_iter().enumerate() {
        let y = hero.y + hero.height + bp + i as u32 * 3 * line;
        if y + line > s.browser.y + s.browser.height {
            break;
        }
        let color = if i == 0 { p.foreground } else { p.dim };
        let r = Rect {
            x: s.browser.x + bp,
            y,
            width: (f64::from(s.browser.width.saturating_sub(2 * bp)) * w).round() as u32,
            height: line,
        };
        canvas.fill_rounded_gradient(r, line / 2, color, color, 255);
    }
}
