//! `scootbg sample-image`: an image's pixels at a bounded size, for
//! `scoot look new --from-image`.
//!
//! The file goes through exactly what `check-image` runs (the byte cap, the
//! pixel cap from the header, a full decode), so a look is only ever made
//! from an image scootbg can show. The decoded image is then area-averaged
//! (a box filter in integer arithmetic, so the result is exact and the same
//! on every machine) down to at most [`MAX_SIDE`] pixels on its long edge,
//! in its displayed orientation (EXIF applied), and written to stdout as a
//! binary pixel map: `P6\n<w> <h>\n255\n` and `w × h × 3` bytes. An image
//! already that small is copied pixel for pixel. Transparency is flattened
//! over black, as `check-image` decodes it.

use std::path::Path;

use crate::check::checked_decode;
use crate::image::decode::Decoded;

#[cfg(test)]
mod tests;

/// The longest edge written, in pixels: enough rows that the bar band (the
/// top 4 %) is several rows tall, few enough that a look's generator costs
/// milliseconds whatever the source.
pub const MAX_SIDE: u32 = 256;

/// The largest `--max` accepted: a thumbnail of a 4K output's picker
/// column, with room, and still a bounded write (3 MiB at 1024 × 1024).
pub const MAX_MAX_SIDE: u32 = 1024;

/// The size an image of `width` × `height` is sampled at: unchanged when
/// its long edge fits `max`, else scaled so the long edge is `max` and the
/// short one keeps the aspect (rounded, at least 1).
pub fn target_size(width: u32, height: u32, max: u32) -> (u32, u32) {
    let long = width.max(height);
    if long <= max || long == 0 {
        return (width, height);
    }
    let scale = |side: u32| {
        let scaled = (u64::from(side) * u64::from(max) + u64::from(long) / 2) / u64::from(long);
        // At most `max`, so the cast is exact.
        scaled.clamp(1, u64::from(max)) as u32
    };
    (scale(width), scale(height))
}

/// Area-averages `decoded`, in displayed orientation, to [`target_size`]
/// with `max`: each output pixel is the rounded mean of the source pixels
/// whose displayed coordinates fall in it (`floor(t · src / dst)` to
/// `floor((t + 1) · src / dst)` on each axis, so the bins tile the image
/// exactly). Returns the size and `w × h × 3` bytes.
pub fn downsample(decoded: &Decoded, max: u32) -> (u32, u32, Vec<u8>) {
    let (dw, dh) = decoded.orientation.displayed(decoded.width, decoded.height);
    let (tw, th) = target_size(dw, dh, max);
    let mut out = Vec::with_capacity(tw as usize * th as usize * 3);
    if dw == 0 || dh == 0 || decoded.rgb.len() < dw as usize * dh as usize * 3 {
        return (0, 0, Vec::new());
    }
    let walk = decoded.orientation.walk(decoded.width, decoded.height);
    let edge = |t: u32, src: u32, dst: u32| (u64::from(t) * u64::from(src) / u64::from(dst)) as u32;
    let xs: Vec<u32> = (0..=tw).map(|t| edge(t, dw, tw)).collect();
    let mut sums = vec![[0u64; 3]; tw as usize];
    let mut counts = vec![0u64; tw as usize];
    for ty in 0..th {
        let (y0, y1) = (edge(ty, dh, th), edge(ty + 1, dh, th));
        sums.iter_mut().for_each(|s| *s = [0; 3]);
        counts.iter_mut().for_each(|c| *c = 0);
        for y in y0..y1 {
            // The stored index of displayed (0, y); each step right adds
            // `dx`. Every index stays inside the image: `walk` maps the
            // displayed rectangle onto the stored one exactly.
            let row = walk.start as isize + y as isize * walk.dy;
            for (tx, bounds) in xs.windows(2).enumerate() {
                let (x0, x1) = (bounds[0], bounds[1]);
                let sum = &mut sums[tx];
                for x in x0..x1 {
                    let index = usize::try_from(row + x as isize * walk.dx)
                        .ok()
                        .and_then(|i| i.checked_mul(3));
                    if let Some(px) = index.and_then(|i| decoded.rgb.get(i..i.checked_add(3)?)) {
                        sum[0] += u64::from(px[0]);
                        sum[1] += u64::from(px[1]);
                        sum[2] += u64::from(px[2]);
                    }
                }
                counts[tx] += u64::from(x1 - x0);
            }
        }
        for (sum, &count) in sums.iter().zip(&counts) {
            let count = count.max(1);
            for channel in sum {
                // A mean of bytes is a byte.
                out.push(((channel + count / 2) / count) as u8);
            }
        }
    }
    (tw, th, out)
}

/// A binary pixel map of `rgb`.
pub fn ppm(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
    let header = format!("P6\n{width} {height}\n255\n");
    let mut out = Vec::with_capacity(header.len() + rgb.len());
    out.extend_from_slice(header.as_bytes());
    out.extend_from_slice(rgb);
    out
}

/// The pixel map `sample-image` prints for the image at `path`, at most
/// `max` pixels on its long edge.
pub fn sample(path: &Path, max: u32) -> Result<Vec<u8>, String> {
    let (_, decoded) = checked_decode(path)?;
    let (width, height, rgb) = downsample(&decoded, max.clamp(1, MAX_MAX_SIDE));
    if width == 0 || height == 0 {
        return Err(format!("{}: the image has no pixels", path.display()));
    }
    Ok(ppm(width, height, &rgb))
}
