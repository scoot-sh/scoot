//! The frosted backdrop's cost on the decode worker, beside the lock
//! picture's: an `#[ignore]`d test, run by hand in a release build:
//!
//! ```sh
//! cargo test --release -p scootbg --bin scootbg -- --ignored --nocapture \
//!     --test-threads 1 backdrop::bench
//! ```
//!
//! For each size, nine runs of [`small`] (the area average to 480 pixels
//! and the BGRA copy), printed with the lock picture's whole cost on the
//! same frame for scale: the `set` grows by `small`'s time, once per image
//! and size.

use std::time::Instant;

use super::*;
use crate::lockblur::blurred_png;

fn ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}

/// A frame with large smooth areas and fine detail, like a photograph (the
/// lock blur bench's).
fn frame(width: u32, height: u32) -> Vec<u8> {
    let mut buffer = vec![0_u8; width as usize * height as usize * 4];
    let mut noise = 0x2545_F491_u32;
    for y in 0..height {
        for x in 0..width {
            noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let grain = (noise >> 28) as u8;
            let at = (y as usize * width as usize + x as usize) * 4;
            buffer[at] = ((x * 255 / width) as u8).wrapping_add(grain);
            buffer[at + 1] = ((y * 255 / height) as u8).wrapping_add(grain);
            buffer[at + 2] = (((x + y) * 255 / (width + height)) as u8).wrapping_add(grain);
        }
    }
    buffer
}

#[test]
#[ignore = "a benchmark: run by hand in a release build, see the module docs"]
fn cost() {
    for (width, height) in [(1920, 1080), (2560, 1440), (3840, 2160)] {
        let buffer = frame(width, height);
        let stride = width as usize * 4;
        let mut backdrop = Vec::new();
        let mut lock = Vec::new();
        for _ in 0..9 {
            let t = Instant::now();
            let picture = small(&buffer, width, height, stride).unwrap();
            backdrop.push(ms(t));
            std::hint::black_box(picture);
            let t = Instant::now();
            let png = blurred_png(&buffer, width, height, stride).unwrap();
            lock.push(ms(t));
            std::hint::black_box(png);
        }
        backdrop.sort_by(f64::total_cmp);
        lock.sort_by(f64::total_cmp);
        let dims = crate::lockblur::small_dims_within(width, height, LONG_SIDE).unwrap();
        println!(
            "{width}x{height} -> {}x{}: backdrop median {:.2} ms (min {:.2}); lock picture median {:.2} ms (min {:.2})",
            dims.0, dims.1, backdrop[4], backdrop[0], lock[4], lock[0]
        );
    }
}
