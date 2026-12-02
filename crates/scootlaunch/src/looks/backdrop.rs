//! The frosted backdrop: the output's wallpaper, blurred, under the
//! picker's fill.
//!
//! On the CPU tier nothing blurs live content, so the picker never blurs
//! anything. scootbg already makes a blurred copy of each output's
//! wallpaper for the lock screen, once per wallpaper change on its worker
//! (`crates/scootbg/src/lockblur.rs`): a small PNG per output under
//! `$XDG_RUNTIME_DIR/scootbg-NAME.lockscreen/`, listed in its `index`
//! (`OUTPUT<TAB>FILE` lines). The picker reads that one picture and
//! upscales the part of it under the pane, bilinear, once per open, size
//! or wallpaper change: one blur path for the desktop, never a blur per
//! frame. Only the wallpaper shows through, never windows; the fill's
//! tint ([`super::inks`]) keeps every text legible over any of it.
//!
//! No picture (no scootbg, an output it does not list, an unreadable
//! file) is the plain fill.

use std::path::{Path, PathBuf};

use scootui::color::Color;
use scootui::icon::image::{Image, MAX_SIDE};

#[cfg(test)]
mod tests;

/// The lock picture directory for this session (as scootbg names it).
pub fn lock_dir() -> Option<PathBuf> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty())?;
    let runtime = PathBuf::from(runtime);
    if !runtime.is_absolute() {
        return None;
    }
    let display = display_name(std::env::var_os("WAYLAND_DISPLAY").as_deref())?;
    Some(runtime.join(format!("scootbg-{display}.lockscreen")))
}

/// scootbg's display name: the final component of `WAYLAND_DISPLAY`
/// (`wayland-0` unset), bytes outside `[A-Za-z0-9._-]` as `_`.
pub fn display_name(display: Option<&std::ffi::OsStr>) -> Option<String> {
    use std::os::unix::ffi::OsStrExt as _;
    let Some(value) = display.filter(|v| !v.is_empty()) else {
        return Some("wayland-0".to_owned());
    };
    let bytes = value.as_bytes();
    let last = match bytes.iter().rposition(|&b| b == b'/') {
        Some(slash) => &bytes[slash + 1..],
        None => bytes,
    };
    if last.is_empty() {
        return None;
    }
    Some(
        last.iter()
            .map(|&b| {
                if b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-') {
                    char::from(b)
                } else {
                    '_'
                }
            })
            .collect(),
    )
}

/// The picture `index` lists for `output`: only a file directly inside
/// `dir` (a line naming anything else is ignored), the first line naming
/// the output. With no output name, the only line, if there is one.
pub fn picture_for(dir: &Path, index: &str, output: Option<&str>) -> Option<PathBuf> {
    let mut lines = index
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .filter(|(name, _)| !name.is_empty());
    let file = match output {
        Some(output) => lines.find(|(name, _)| *name == output)?.1,
        None => {
            let (_, file) = lines.next()?;
            if lines.next().is_some() {
                return None;
            }
            file
        }
    };
    let path = Path::new(file);
    (path.parent() == Some(dir) && path.file_name().is_some()).then(|| path.to_owned())
}

/// The lock picture for `output`, decoded (at most 1024 a side, as every
/// scootui PNG); `None` without one.
pub fn load(output: Option<&str>) -> Option<Image> {
    let dir = lock_dir()?;
    let index = std::fs::read(dir.join("index")).ok()?;
    if index.len() > 64 * 1024 {
        return None;
    }
    let index = std::str::from_utf8(&index).ok()?;
    let file = picture_for(&dir, index, output)?;
    scootui::icon::image::load(&file).ok()
}

/// Where the pane sits on its output, in device pixels: the output's
/// size and the pane's rectangle on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub output: (f64, f64),
    pub x: f64,
    pub y: f64,
}

/// Fills `dst` (`width × height` BGRA, premultiplied) with the part of
/// `picture` under the pane, scaled to the output bilinear, with `fill`
/// at `tint` (out of 255) over it; no picture is `fill` alone at full
/// strength. Opaque either way. Allocates nothing.
pub fn compose(
    picture: Option<&Image>,
    at: Placement,
    fill: Color,
    tint: u8,
    dst: &mut [u8],
    width: u32,
    height: u32,
) {
    let len = width as usize * height as usize * 4;
    let Some(dst) = dst.get_mut(..len) else {
        return;
    };
    let usable = picture.filter(|p| {
        p.width() > 0
            && p.height() > 0
            && p.width() <= MAX_SIDE
            && p.pixels().len() >= p.width() as usize * p.height() as usize * 4
            && at.output.0 > 0.0
            && at.output.1 > 0.0
    });
    let Some(picture) = usable else {
        for px in dst.as_chunks_mut::<4>().0 {
            *px = [fill.b, fill.g, fill.r, 255];
        }
        return;
    };
    let (pw, ph) = (picture.width() as usize, picture.height() as usize);
    let (sx, sy) = (pw as f64 / at.output.0, ph as f64 / at.output.1);
    let pixels = picture.pixels();
    let t = u32::from(tint);
    let under = 255 - t;
    let tint_b = u32::from(fill.b) * t + 127;
    let tint_g = u32::from(fill.g) * t + 127;
    let tint_r = u32::from(fill.r) * t + 127;
    let stride = pw * 4;
    // Bilinear in 8-bit fixed point. Each output row first blends its two
    // source rows into `blend` (8.8, so at most 255 << 8), then every
    // output pixel lerps two neighbours of it: two loads a channel, not
    // four. Across a row the source x is linear in x: 16.16 fixed point,
    // so the inner loop has no float rounding (a libm call on baseline
    // x86-64). Pictures are at most MAX_SIDE wide (checked above), panes a
    // few thousand pixels: every value fits an i64, every product a u32.
    let mut blend = [0u32; 3 * MAX_SIDE as usize];
    let x0_fixed = (((at.x + 0.5) * sx - 0.5) * 65536.0).round() as i64;
    let step_fixed = (sx * 65536.0).round() as i64;
    let last_fixed = ((pw - 1) as i64) << 16;
    let mut blended_for = None;
    for (y, row) in dst.chunks_exact_mut(width as usize * 4).enumerate() {
        let fy = ((at.y + y as f64 + 0.5) * sy - 0.5).clamp(0.0, (ph - 1) as f64);
        let y0 = fy.floor() as usize;
        let y1 = (y0 + 1).min(ph - 1);
        let wy = ((fy - fy.floor()) * 256.0).round() as u32;
        if blended_for != Some((y0, wy)) {
            // In range: y0, y1 < ph and `pixels` holds pw × ph pixels.
            let (Some(r0), Some(r1)) = (
                pixels.get(y0 * stride..(y0 + 1) * stride),
                pixels.get(y1 * stride..(y1 + 1) * stride),
            ) else {
                return;
            };
            let (top, bottom) = (256 - wy, wy);
            for ((out, p0), p1) in blend
                .as_chunks_mut::<3>()
                .0
                .iter_mut()
                .zip(r0.as_chunks::<4>().0)
                .zip(r1.as_chunks::<4>().0)
            {
                for k in 0..3 {
                    out[k] = u32::from(p0[k]) * top + u32::from(p1[k]) * bottom;
                }
            }
            blended_for = Some((y0, wy));
        }
        for (x, px) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let fx = (x0_fixed + x as i64 * step_fixed).clamp(0, last_fixed);
            let x0 = (fx >> 16) as usize;
            let a = x0 * 3;
            let b = (x0 + 1).min(pw - 1) * 3;
            let wx = ((fx & 0xffff) >> 8) as u32;
            let (Some(left), Some(right)) = (blend.get(a..a + 3), blend.get(b..b + 3)) else {
                continue;
            };
            let channel = |k: usize| (left[k] * (256 - wx) + right[k] * wx + (1 << 15)) >> 16;
            // The lock picture is opaque (premultiplied at alpha 255).
            *px = [
                ((tint_b + channel(0) * under) / 255) as u8,
                ((tint_g + channel(1) * under) / 255) as u8,
                ((tint_r + channel(2) * under) / 255) as u8,
                255,
            ];
        }
    }
}
