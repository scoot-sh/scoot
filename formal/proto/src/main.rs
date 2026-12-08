//! Prototype: the water-filling `distribute` from `formal/lean/ScootLayout.lean`,
//! measured against the fixed-point loop it replaced in
//! `crates/scoot-core/src/layout.rs`. The reference loop is copied here on
//! purpose: the real function is now the water-filling one.
//!
//! ```text
//! cargo run --release --manifest-path formal/proto/Cargo.toml
//! ```
//!
//! The differential check is exhaustive over a corpus of small column shapes
//! (not a proof; the Lean file proves the spec, and Kani checks the real Rust
//! arithmetic). The benchmark reports both time and allocation count per call,
//! because `arrange` runs every frame and CLAUDE.md forbids heap allocation on
//! that path.

use std::alloc::{GlobalAlloc, Layout as AllocLayout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

struct Counting;

static ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: AllocLayout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: AllocLayout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: AllocLayout, new_size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static A: Counting = Counting;

/// The optimised shape: clamp once, find the highest reachable level by
/// binary search, then hand the remainder to the lowest indices. One output
/// allocation; no scratch vectors.
fn waterfill(total: i32, mins: &[i32]) -> Vec<i32> {
    let n = mins.len();
    if n == 0 {
        return Vec::new();
    }
    let cap = total
        .saturating_sub((n as i32).saturating_sub(1))
        .max(1);
    let clamp = |m: i32| m.clamp(1, cap);
    let sum: i64 = mins.iter().map(|&m| i64::from(clamp(m))).sum();
    if sum > i64::from(total) {
        return mins.iter().map(|&m| clamp(m)).collect();
    }
    if n == 1 {
        return vec![total];
    }
    // No entry can be raised above `total / n`; every one is at least 1.
    let mut lo = 1i32;
    let mut hi = total / n as i32;
    while lo < hi {
        let mid = lo + (hi - lo + 1) / 2;
        let level: i64 = mins
            .iter()
            .map(|&m| i64::from(clamp(m)).max(i64::from(mid)))
            .sum();
        if level <= i64::from(total) {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let level = lo;
    let mut remainder = i64::from(total)
        - mins
            .iter()
            .map(|&m| i64::from(clamp(m)).max(i64::from(level)))
            .sum::<i64>();
    let mut out = Vec::with_capacity(n);
    for &m in mins {
        let clamped = clamp(m);
        let base = clamped.max(level);
        if remainder > 0 && clamped <= level {
            out.push(base + 1);
            remainder -= 1;
        } else {
            out.push(base);
        }
    }
    out
}

/// The loop `distribute` replaced, kept verbatim (saturating fixes included)
/// as the oracle for the differential check.
fn reference(total: i32, mins: &[i32]) -> Vec<i32> {
    let cap = total
        .saturating_sub((mins.len() as i32).saturating_sub(1))
        .max(1);
    let mins: Vec<i32> = mins.iter().map(|&min| min.clamp(1, cap)).collect();
    let mut fixed = vec![false; mins.len()];
    loop {
        let free: Vec<usize> = (0..mins.len()).filter(|&i| !fixed[i]).collect();
        if free.is_empty() {
            return mins;
        }
        let taken: i32 = mins
            .iter()
            .zip(&fixed)
            .filter(|(_, f)| **f)
            .map(|(m, _)| *m)
            .fold(0, i32::saturating_add);
        let available = total.saturating_sub(taken).max(0);
        let share = available / free.len() as i32;
        let too_small: Vec<usize> = free.iter().copied().filter(|&i| mins[i] > share).collect();
        if too_small.is_empty() {
            let mut spare = available - share * free.len() as i32;
            let mut sizes = mins.clone();
            for i in free {
                sizes[i] = share + i32::from(spare > 0);
                spare -= 1;
            }
            return sizes;
        }
        for i in too_small {
            fixed[i] = true;
        }
    }
}

fn allocations(f: impl FnOnce()) -> usize {
    ALLOCS.store(0, Ordering::Relaxed);
    f();
    ALLOCS.load(Ordering::Relaxed)
}

fn check_shape(total: i32, mins: &[i32]) -> bool {
    let old = reference(total, mins);
    let new = waterfill(total, mins);
    if old != new {
        eprintln!("mismatch total={total} mins={mins:?}: old={old:?} new={new:?}");
        return false;
    }
    true
}

fn differential() -> bool {
    let values = [
        i32::MIN,
        i32::MIN + 1,
        -10,
        -1,
        0,
        1,
        2,
        3,
        7,
        16,
        64,
        255,
        256,
        1000,
        i32::MAX - 1,
        i32::MAX,
    ];
    let mut checked = 0u64;
    for n in 0..=4usize {
        // Every combination of `values` as a minimum set, for a spread of
        // totals. n=4 with 16 values is 65k shapes per total; keep the total
        // list short but include negatives, zero, and extremes.
        let totals = [
            i32::MIN,
            -100,
            -1,
            0,
            1,
            2,
            3,
            10,
            100,
            570,
            1000,
            10_000,
            i32::MAX / 2,
            i32::MAX - 1,
            i32::MAX,
        ];
        let mut mins = vec![0i32; n];
        let mut idx = vec![0usize; n];
        loop {
            for i in 0..n {
                mins[i] = values[idx[i]];
            }
            for &total in &totals {
                if !check_shape(total, &mins) {
                    return false;
                }
                checked += 1;
            }
            // odometer
            let mut i = 0;
            loop {
                if i == n {
                    break;
                }
                idx[i] += 1;
                if idx[i] < values.len() {
                    break;
                }
                idx[i] = 0;
                i += 1;
            }
            if i == n {
                break;
            }
        }
    }
    println!("differential: {checked} shapes agree");
    true
}

fn main() {
    if !differential() {
        std::process::exit(1);
    }

    // A column as `World::column_heights` builds one: 1080 high, 12 gap,
    // 1-6 windows, minimum heights from zero to a third of the screen.
    let shapes: Vec<(i32, Vec<i32>)> = (1..=6)
        .flat_map(|n| {
            let total = 1080 - 12 * (n as i32 - 1);
            (0..8)
                .map(move |seed| {
                    let mins: Vec<i32> = (0..n)
                        .map(|i| ((seed * 37 + i * 53) % 400) as i32)
                        .collect();
                    (total, mins)
                })
                .collect::<Vec<_>>()
        })
        .collect();

    let rounds = 200_000;
    for (label, f) in [
        ("old", reference as fn(i32, &[i32]) -> Vec<i32>),
        ("new", waterfill as fn(i32, &[i32]) -> Vec<i32>),
    ] {
        // Warm up.
        for (total, mins) in &shapes {
            black_box(f(*total, mins));
        }
        let allocs = allocations(|| {
            for (total, mins) in &shapes {
                black_box(f(*total, mins));
            }
        });
        let start = Instant::now();
        for _ in 0..rounds {
            for (total, mins) in &shapes {
                black_box(f(*total, mins));
            }
        }
        let elapsed = start.elapsed();
        let calls = rounds * shapes.len() as u32;
        println!(
            "{label}: {:?}/call over {calls} calls, {:.2} allocations/call",
            elapsed / calls,
            allocs as f64 / shapes.len() as f64
        );
    }
}
