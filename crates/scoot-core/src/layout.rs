//! Pure layout arithmetic: spans, gaps and minimums. Nothing here knows about
//! windows, outputs or platforms.

/// Width of a column taking `proportion` of `available`, sized so columns whose
/// proportions sum to 1.0 fill it exactly, gaps included. Never below `min`,
/// and never below 1.
pub fn column_width(available: i32, gap: i32, proportion: f64, min: i32) -> i32 {
    let width = (f64::from(available.saturating_add(gap)) * proportion).round() as i32;
    width.saturating_sub(gap).max(min).max(1)
}

/// The start of each span laid end to end with `gap` between them, and the
/// total length of that strip. Saturates rather than overflowing.
///
/// Takes the widths as an iterator so a caller holding them inside richer
/// per-column records need not copy them out into a `Vec` of their own first.
pub fn starts(widths: impl ExactSizeIterator<Item = i32>, gap: i32) -> (Vec<i32>, i32) {
    let mut starts = Vec::with_capacity(widths.len());
    let mut x: i32 = 0;
    for (i, width) in widths.enumerate() {
        if i > 0 {
            x = x.saturating_add(gap);
        }
        starts.push(x);
        x = x.saturating_add(width);
    }
    (starts, x)
}

/// The scroll offset that brings `[start, start + len)` into a viewport of
/// `view_len` currently at `view`, moving as little as possible and never past
/// either end of a strip of `strip_len`. The edge sums saturate rather than
/// overflowing, the same discipline as `starts` below.
pub fn scroll_into_view(view: i32, view_len: i32, start: i32, len: i32, strip_len: i32) -> i32 {
    let wanted = if start < view || len >= view_len {
        start
    } else if start.saturating_add(len) > view.saturating_add(view_len) {
        start.saturating_add(len).saturating_sub(view_len)
    } else {
        view
    };
    wanted.clamp(0, (strip_len - view_len).max(0))
}

/// Splits `total` into one span per entry of `mins`, as evenly as possible.
/// Every span gets at least its minimum and at least 1; a minimum is capped so
/// the other spans can keep 1 each. If the capped minimums still exceed
/// `total`, each span gets exactly its minimum and the result overflows.
///
/// Water-filling, not iteration: the level every entry is raised to is the
/// largest `L` with `sum(max(min, L)) <= total` (binary search, at most
/// `log2(total / n)` probes), and the remainder goes to the lowest indices
/// with `min <= L`. This is the same answer as the old fixed-point loop for
/// every shape: `formal/lean/ScootLayout.lean` proves the contract
/// (`waterfill_sum_feasible`) and the refinement against the old loop
/// (`reference_eq_waterfill`), and the differential test below checks the two
/// implementations against each other. It is one pass and one allocation
/// instead of five to seven, which matters because `arrange` runs every frame.
pub fn distribute(total: i32, mins: &[i32]) -> Vec<i32> {
    let cap = total
        .saturating_sub((mins.len() as i32).saturating_sub(1))
        .max(1);
    let clamped = |m: i32| m.clamp(1, cap);
    let sum: i64 = mins.iter().map(|&m| i64::from(clamped(m))).sum();
    if sum > i64::from(total) {
        return mins.iter().map(|&m| clamped(m)).collect();
    }
    let n = mins.len();
    if n == 0 {
        return Vec::new();
    }
    if n == 1 {
        // Feasible means the one minimum fits, and the whole total is its slot.
        return vec![total];
    }
    // Below the feasible check the total is at least `n`, so the level is at
    // least 1; no entry can rise above `total / n`.
    let mut lo = 1;
    let mut hi = total / n as i32;
    while lo < hi {
        let mid = lo + (hi - lo + 1) / 2;
        let raised: i64 = mins
            .iter()
            .map(|&m| i64::from(clamped(m)).max(i64::from(mid)))
            .sum();
        if raised <= i64::from(total) {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let level = lo;
    let mut remainder = i64::from(total)
        - mins
            .iter()
            .map(|&m| i64::from(clamped(m)).max(i64::from(level)))
            .sum::<i64>();
    let mut sizes = Vec::with_capacity(n);
    for &m in mins {
        let m = clamped(m);
        let base = m.max(level);
        if remainder > 0 && m <= level {
            sizes.push(base + 1);
            remainder -= 1;
        } else {
            sizes.push(base);
        }
    }
    debug_assert_eq!(remainder, 0, "the remainder must fit below the level");
    sizes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halves_fill_the_space_exactly() {
        let width = column_width(980, 10, 0.5, 0);
        assert_eq!(width + 10 + width, 980);
    }

    #[test]
    fn column_width_respects_minimum() {
        assert_eq!(column_width(980, 10, 0.5, 600), 600);
    }

    #[test]
    fn distribute_evenly_with_remainder() {
        assert_eq!(distribute(100, &[0, 0, 0]), vec![34, 33, 33]);
    }

    #[test]
    fn distribute_honours_minimums() {
        assert_eq!(distribute(100, &[60, 0]), vec![60, 40]);
        assert_eq!(distribute(100, &[0, 70, 0]), vec![15, 70, 15]);
    }

    #[test]
    fn distribute_overflows_when_minimums_do_not_fit() {
        assert_eq!(distribute(100, &[80, 80]), vec![80, 80]);
    }

    #[test]
    fn distribute_never_hands_out_zero() {
        assert_eq!(distribute(570, &[580, 0]), vec![569, 1]);
        assert_eq!(distribute(2, &[0, 0, 0]), vec![1, 1, 1]);
    }

    #[test]
    fn starts_saturate_instead_of_overflowing() {
        let (_, strip) = starts([i32::MAX, i32::MAX].into_iter(), 10);
        assert_eq!(strip, i32::MAX);
    }

    #[test]
    fn scroll_moves_the_least_needed() {
        // Already visible: stay put.
        assert_eq!(scroll_into_view(0, 100, 10, 50, 300), 0);
        // Past the right edge: line up the right edges.
        assert_eq!(scroll_into_view(0, 100, 150, 50, 300), 100);
        // Past the left edge: line up the left edges.
        assert_eq!(scroll_into_view(100, 100, 20, 50, 300), 20);
        // Never scroll beyond the end of the strip.
        assert_eq!(scroll_into_view(250, 100, 0, 50, 80), 0);
    }

    #[test]
    fn scroll_into_view_saturates_instead_of_overflowing() {
        // A naive `start + len` here is `i32::MAX + 100`. Saturation changes the
        // branch taken, but both paths land on the same final clamp.
        assert_eq!(
            scroll_into_view(i32::MAX - 60, 200, i32::MAX - 50, 150, i32::MAX),
            i32::MAX - 200
        );
    }

    /// The fixed-point loop `distribute` used to be, kept as the oracle for
    /// the differential test below.
    fn distribute_reference(total: i32, mins: &[i32]) -> Vec<i32> {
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

    #[test]
    fn waterfill_matches_the_reference_loop() {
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
        for n in 0..=3usize {
            let mut mins = vec![0i32; n];
            let mut idx = vec![0usize; n];
            loop {
                for i in 0..n {
                    mins[i] = values[idx[i]];
                }
                for &total in &totals {
                    assert_eq!(
                        distribute(total, &mins),
                        distribute_reference(total, &mins),
                        "total={total} mins={mins:?}"
                    );
                }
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

        // Random shapes, including wider columns than the exhaustive pass.
        let mut state = 0x2545_F491_4F6C_DD1D_u64;
        let mut next = || {
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            state.wrapping_mul(0x2545_F491_4F6C_DD1D)
        };
        for _ in 0..200_000 {
            let n = (next() % 41) as usize;
            let total = match next() % 8 {
                0 => i32::MIN,
                1 => i32::MAX,
                2 => -1,
                3 => 0,
                _ => next() as i32,
            };
            let mins: Vec<i32> = (0..n)
                .map(|_| match next() % 8 {
                    0 => i32::MAX,
                    1 => i32::MIN,
                    2 => -1,
                    3 => 0,
                    _ => next() as i32,
                })
                .collect();
            assert_eq!(
                distribute(total, &mins),
                distribute_reference(total, &mins),
                "total={total} mins={mins:?}"
            );
        }

        // Wide columns: the binary search and the lowest-index remainder have
        // to agree with the loop past the small-column exhaustive pass.
        for n in [41usize, 50, 64, 100, 257, 1000] {
            for _ in 0..20 {
                let total = (next() % 20_000) as i32;
                let mins: Vec<i32> = (0..n).map(|_| (next() % 600) as i32).collect();
                assert_eq!(
                    distribute(total, &mins),
                    distribute_reference(total, &mins),
                    "n={n} total={total}"
                );
            }
        }
    }

    /// Kani found the `available + gap` and fixed-minimum sum overflows. The
    /// layout never reaches them from a real output, but the functions are
    /// total and must not panic when handed one (a future platform, a test,
    /// or a hand-built `World`).
    #[test]
    fn extreme_inputs_saturate_instead_of_panicking() {
        assert!(column_width(i32::MAX, 1, 0.5, 0) >= 1);
        assert!(column_width(0, i32::MIN, 0.5, 0) >= 1);
        assert!(column_width(i32::MIN, i32::MAX, f64::NAN, 0) >= 1);

        let out = distribute(i32::MAX, &[i32::MAX, i32::MAX, 1]);
        assert_eq!(out.len(), 3);
        assert!(out.iter().all(|&height| height >= 1));
    }
}
