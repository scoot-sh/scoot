#!/bin/sh
# The Rust compositor's animation curves, summed up into the number that
# scoot/motion_tests.blood asserts. Usage: motion-curves.sh CRATES
set -eu
dir=$(mktemp -d)
trap 'rm -r "$dir"' EXIT
cat > "$dir/main.rs" <<END
#[allow(dead_code)]
#[path = "$1/scoot-rt/src/easing.rs"]
mod easing;
use easing::*;
use std::time::{Duration, Instant};
fn main() {
    let start = Instant::now();
    let mut sum: u64 = 0xcbf29ce484222325;
    for easing in [Easing::EaseOut, Easing::Linear, Easing::Spring] {
        for length in [1u64, 150, 333, 500] {
            for step in 0..101u64 {
                let now = start + Duration::from_nanos(length * 1_000_000 * step / 97);
                for to in [-1931i32, -1, 0, 640, 5120] {
                    // As `slide_position` in animation.rs.
                    let factor = easing_factor(progress(now, start, Duration::from_millis(length)), easing);
                    let at = 100 + ((to as i64 - 100) as f64 * f64::from(factor)).round() as i32;
                    sum = (sum ^ (i64::from(at) + 100_000) as u64).wrapping_mul(0x100000001b3);
                }
            }
        }
    }
    println!("{sum:#x}");
}
END
# Its tests are in a file of their own, left out here.
rustc -O --edition 2024 -o "$dir/curves" "$dir/main.rs"
"$dir/curves"
