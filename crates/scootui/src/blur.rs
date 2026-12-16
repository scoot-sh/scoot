//! The box blur a backdrop is softened with, once per change: three box
//! passes along each axis approximate a Gaussian (scootbg's lock blur does
//! the same, `crates/scootbg/src/lockblur.rs`), on packed `B, G, R, 255`
//! pixels (the alpha blurs to 255 again), edges clamped so the border does
//! not darken. Both passes run along rows, which keeps the reads in order.

/// The largest box radius, in picture pixels: a picture is at most 480
/// wide, and a blur past this is a flat color anyway.
#[cfg(feature = "frost")]
pub const MAX_RADIUS: u32 = 128;

/// Passes: three box passes approximate a Gaussian.
const PASSES: usize = 3;

/// Blurs `pixels` (`dims` in size, 4 bytes a pixel) by `PASSES` boxes of
/// `radius` along each axis. Radius 0, or pixels shorter than `dims`
/// say, leave them as they are.
pub fn boxes(pixels: &mut [u8], (width, height): (u32, u32), radius: usize) {
    let (w, h) = (width as usize, height as usize);
    if radius == 0 || w == 0 || h == 0 || pixels.len() < w * h * 4 {
        return;
    }
    let pixels = &mut pixels[..w * h * 4];
    // Per blur (never per frame): one row, the source of a vertical pass
    // and its running sums.
    let mut line = vec![0_u8; w * 4];
    let mut source = vec![0_u8; w * h * 4];
    let mut sums = vec![0_u32; w * 4];
    for _ in 0..PASSES {
        for row in pixels.chunks_exact_mut(w * 4) {
            across(row, &mut line, radius);
        }
        columns(pixels, &mut source, &mut sums, (w, h), radius);
    }
}

/// One horizontal box blur of a row of `B, G, R, A` pixels, all four
/// bytes at once (the alpha is 255 throughout and stays so). Edges
/// clamped, rounded to nearest.
fn across(row: &mut [u8], line: &mut [u8], radius: usize) {
    let len = row.len() / 4;
    let Some(line) = line.get_mut(..row.len()) else {
        return;
    };
    line.copy_from_slice(row);
    let pixels = line.as_chunks::<4>().0;
    let pixel = |i: usize| pixels[i.min(len - 1)].map(u32::from);
    let window = (2 * radius + 1) as u32;
    let mut sum = [0_u32; 4];
    for k in 0..=2 * radius {
        let p = pixel(k.saturating_sub(radius));
        for c in 0..4 {
            sum[c] += p[c];
        }
    }
    let divide = Divide::by(window);
    for (i, out) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        for c in 0..4 {
            out[c] = divide.rounded(sum[c]);
        }
        let (gone, new) = (pixel(i.saturating_sub(radius)), pixel(i + radius + 1));
        for c in 0..4 {
            sum[c] = sum[c] + new[c] - gone[c];
        }
    }
}

/// One vertical box blur of every column at once, row by row: running
/// sums of whole rows, so the picture is read in order (a column at a
/// time would stride a whole row between samples). Edges clamped, rounded
/// to nearest.
fn columns(
    pixels: &mut [u8],
    source: &mut [u8],
    sums: &mut [u32],
    (w, h): (usize, usize),
    radius: usize,
) {
    let stride = w * 4;
    source.copy_from_slice(pixels);
    let row = |y: usize| &source[y.min(h - 1) * stride..][..stride];
    sums.fill(0);
    // The window of row 0 covers -radius..=radius, clamped to the picture.
    for k in 0..=2 * radius {
        for (sum, &value) in sums.iter_mut().zip(row(k.saturating_sub(radius))) {
            *sum += u32::from(value);
        }
    }
    // Up to 2 × 128 + 1 rows of 255: far inside a u32.
    let divide = Divide::by((2 * radius + 1) as u32);
    for y in 0..h {
        let out = &mut pixels[y * stride..][..stride];
        // Every byte, the alpha's too: it is 255 throughout, and a box
        // of 255s is 255, so the loop needs no branch.
        for (value, &sum) in out.iter_mut().zip(sums.iter()) {
            *value = divide.rounded(sum);
        }
        let (leaving, entering) = (row(y.saturating_sub(radius)), row(y + radius + 1));
        for ((sum, &gone), &new) in sums.iter_mut().zip(leaving).zip(entering) {
            *sum = *sum + u32::from(new) - u32::from(gone);
        }
    }
}

/// Division by a box's width, rounded to nearest, as a multiply and a
/// shift: a hardware divide per byte was most of the blur's time.
#[derive(Clone, Copy)]
struct Divide {
    by: u32,
    /// `⌊2^32 / by⌋ + 1`: for every sum a box of bytes can reach (at most
    /// 257 × 255 plus half the width) `(n × magic) >> 32` is exactly
    /// `⌊n / by⌋`, the error `n × (magic × by − 2^32) / 2^32` staying
    /// under one since `n × by < 2^32`.
    magic: u64,
}

impl Divide {
    fn by(by: u32) -> Self {
        let by = by.max(1);
        Self {
            by,
            magic: (1_u64 << 32) / u64::from(by) + 1,
        }
    }

    /// `(sum + by / 2) / by`, as a byte (a mean of bytes is one).
    fn rounded(self, sum: u32) -> u8 {
        ((u64::from(sum + self.by / 2) * self.magic) >> 32) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::Divide;

    #[test]
    fn the_multiply_divides_exactly_for_every_box_sum() {
        for by in 1..=257_u32 {
            let divide = Divide::by(by);
            for sum in 0..=by * 255 {
                assert_eq!(
                    u32::from(divide.rounded(sum)),
                    (sum + by / 2) / by,
                    "{sum} / {by}"
                );
            }
        }
    }
}
