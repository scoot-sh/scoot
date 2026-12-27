#!/bin/sh
# The Rust compositor's corner masks, summed up into the number that
# scoot/corner_tests.blood asserts. Usage: corner-curves.sh CRATES
set -eu
dir=$(mktemp -d)
trap 'rm -r "$dir"' EXIT
# Without its tests, which are in a file of their own.
sed '/^#\[cfg(test)\]$/{N;/mod tests;/d;}' "$1/scoot/src/compositor/rounded/mask.rs" > "$dir/mask.rs"
cat > "$dir/main.rs" <<END
#![allow(dead_code)]
mod mask;
use mask::*;
$(sed -n '/^pub fn cut_width/,/^}/p' "$1/scoot/src/compositor/rounded.rs")
fn main() {
    let mut sum: u64 = 0xcbf29ce484222325;
    let mut add = |n: i64| sum = (sum ^ n as u64).wrapping_mul(0x100000001b3);
    for profile in [CornerProfile::Circular, CornerProfile::Continuous] {
        for radius in [1, 2, 3, 7, 12, 18, 31, 64] {
            for by in [0, 1, 3, 8] {
                let m = CornerMask::offset(radius, by, profile);
                add(i64::from(m.radius()));
                for y in 0..m.radius() {
                    add(i64::from(m.smooth(y)));
                    add(i64::from(m.full(y)));
                    if by == 0 { add(i64::from(m.staircase(y))); }
                    for x in 0..m.radius() { add(i64::from(m.coverage(x, y))); }
                }
            }
        }
    }
    println!("{sum:#x}");
}
END
rustc -O --edition 2024 -o "$dir/curves" "$dir/main.rs"
"$dir/curves"
