//! Where the wallpaper shows, and its colors as weighted OKLab clusters.
//!
//! All integer arithmetic over quantized OKLab ([`super::oklab::quantize`]),
//! so the result is exact, and the design lab's port gets the same clusters
//! from the same pixels.
//!
//! # Weights
//!
//! A scoot desktop covers most of its wallpaper with windows; what stays
//! visible is the bar band (the bar is translucent, and the wallpaper is
//! what its text sits over), the outer gaps and the screen edges. Pixels
//! are weighted in image coordinates, the image filling the screen:
//!
//! | Region | Rows / columns | Weight |
//! |---|---|---|
//! | Bar band | the top [`BAR_PERCENT`] % of rows (at least one) | [`BAR_WEIGHT`] |
//! | Edges | the outer [`EDGE_PERCENT`] % of columns, left and right, and of rows at the bottom | [`EDGE_WEIGHT`] |
//! | Center | the rest, which windows mostly cover | 1 |
//!
//! # Clustering
//!
//! Median cut, then Lloyd's k-means: the box with the largest
//! `weight × range` (on its widest axis) is split at its weighted median
//! until there are [`K`] boxes or none can split; the boxes' weighted means
//! seed at most [`ITERATIONS`] rounds of k-means. Ties break by index
//! everywhere (the lowest pixel index, the lowest centroid), so the result
//! is one function of the pixels, with no seed to vary.

/// How many clusters at most.
pub const K: usize = 8;
/// Lloyd rounds at most (it usually settles in a few).
pub const ITERATIONS: usize = 12;
/// The bar band: the top 4 % of the image (a 28 px bar is 2.6 % of 1080
/// rows; the band adds the rows just under it).
pub const BAR_PERCENT: u32 = 4;
pub const BAR_WEIGHT: u32 = 4;
/// The edges: 3 % in from the left, right and bottom (the outer gaps and
/// what a column never covers).
pub const EDGE_PERCENT: u32 = 3;
pub const EDGE_WEIGHT: u32 = 2;

/// `ceil(n * percent / 100)`, at least 1.
pub fn band(n: u32, percent: u32) -> u32 {
    // n <= 256 here (`super::MAX_SIDE`), so the product cannot overflow.
    (n.saturating_mul(percent).saturating_add(99) / 100).max(1)
}

/// The weight of pixel (`x`, `y`) of a `w` × `h` image.
pub fn weight(x: u32, y: u32, w: u32, h: u32) -> u32 {
    let edge_x = band(w, EDGE_PERCENT);
    let edge_y = band(h, EDGE_PERCENT);
    if y < band(h, BAR_PERCENT) {
        BAR_WEIGHT
    } else if x < edge_x || x >= w.saturating_sub(edge_x) || y >= h.saturating_sub(edge_y) {
        EDGE_WEIGHT
    } else {
        1
    }
}

/// One cluster: its quantized OKLab centroid and the weight it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cluster {
    pub lab: [i32; 3],
    pub weight: u64,
}

/// `round(sum / weight)` for a positive weight, rounding half up, exactly:
/// `floor((2·sum + weight) / (2·weight))`.
fn mean(sum: i64, weight: i64) -> i32 {
    // |sum| <= 65536 pixels × weight 4 × 10000 < 2^32, so 2·sum + weight
    // is far inside i64, and the quotient is a component in i32 range.
    (2 * sum + weight).div_euclid(2 * weight) as i32
}

fn dist2(p: [i32; 3], q: [i32; 3]) -> i64 {
    let d = |i: usize| i64::from(p[i]) - i64::from(q[i]);
    d(0) * d(0) + d(1) * d(1) + d(2) * d(2)
}

/// The weighted mean of `members` (pixel indices; non-empty, positive
/// total weight).
fn centroid(members: &[usize], labs: &[[i32; 3]], weights: &[u32]) -> ([i32; 3], u64) {
    let mut sum = [0i64; 3];
    let mut total = 0i64;
    for &i in members {
        let w = i64::from(weights[i]);
        total += w;
        for (axis, s) in sum.iter_mut().enumerate() {
            *s += w * i64::from(labs[i][axis]);
        }
    }
    let total = total.max(1);
    (sum.map(|s| mean(s, total)), total as u64)
}

/// The widest axis of `members` and its range (ties: L, then a, then b).
fn widest(members: &[usize], labs: &[[i32; 3]]) -> (usize, i64) {
    let mut lo = [i32::MAX; 3];
    let mut hi = [i32::MIN; 3];
    for &i in members {
        for ((l, h), v) in lo.iter_mut().zip(hi.iter_mut()).zip(labs[i]) {
            *l = (*l).min(v);
            *h = (*h).max(v);
        }
    }
    let mut best = (0, -1i64);
    for (axis, (l, h)) in lo.into_iter().zip(hi).enumerate() {
        let range = i64::from(h) - i64::from(l);
        if range > best.1 {
            best = (axis, range);
        }
    }
    best
}

/// Clusters `labs` (one quantized OKLab color per pixel) weighted by
/// `weights`. At most [`K`] clusters, every one holding weight, sorted by
/// weight (heaviest first; ties by `L`, `a`, `b`). Empty input, no clusters.
pub fn cluster(labs: &[[i32; 3]], weights: &[u32]) -> Vec<Cluster> {
    let n = labs.len().min(weights.len());
    if n == 0 {
        return Vec::new();
    }
    // Median cut.
    let mut boxes: Vec<Vec<usize>> = vec![(0..n).collect()];
    while boxes.len() < K {
        let mut pick: Option<(usize, usize, i64)> = None;
        for (index, members) in boxes.iter().enumerate() {
            if members.len() < 2 {
                continue;
            }
            let (axis, range) = widest(members, labs);
            let total: i64 = members.iter().map(|&i| i64::from(weights[i])).sum();
            let score = range * total;
            if score > 0 && pick.is_none_or(|(_, _, best)| score > best) {
                pick = Some((index, axis, score));
            }
        }
        let Some((index, axis, _)) = pick else { break };
        let mut members = std::mem::take(&mut boxes[index]);
        members.sort_unstable_by_key(|&i| (labs[i][axis], i));
        let total: i64 = members.iter().map(|&i| i64::from(weights[i])).sum();
        // Split after the element where the running weight reaches half,
        // never leaving either side empty.
        let mut running = 0i64;
        let mut cut = members.len() - 1;
        for (position, &i) in members.iter().enumerate() {
            running += i64::from(weights[i]);
            if 2 * running >= total {
                cut = position + 1;
                break;
            }
        }
        let cut = cut.clamp(1, members.len() - 1);
        let upper = members.split_off(cut);
        boxes[index] = members;
        boxes.push(upper);
    }
    let mut centers: Vec<[i32; 3]> = boxes
        .iter()
        .map(|members| centroid(members, labs, weights).0)
        .collect();

    // Lloyd's k-means from the median-cut seeds.
    let mut assign = vec![usize::MAX; n];
    for _ in 0..ITERATIONS {
        let mut changed = false;
        for (i, slot) in assign.iter_mut().enumerate() {
            let mut best = (0usize, i64::MAX);
            for (c, center) in centers.iter().enumerate() {
                let d = dist2(labs[i], *center);
                if d < best.1 {
                    best = (c, d);
                }
            }
            if *slot != best.0 {
                *slot = best.0;
                changed = true;
            }
        }
        if !changed {
            break;
        }
        let mut sums = vec![[0i64; 3]; centers.len()];
        let mut totals = vec![0i64; centers.len()];
        for i in 0..n {
            let (c, w) = (assign[i], i64::from(weights[i]));
            totals[c] += w;
            for axis in 0..3 {
                sums[c][axis] += w * i64::from(labs[i][axis]);
            }
        }
        for (c, center) in centers.iter_mut().enumerate() {
            // A center that lost every pixel keeps its place; it is
            // dropped below if it ends empty.
            if totals[c] > 0 {
                *center = sums[c].map(|s| mean(s, totals[c]));
            }
        }
    }
    let mut totals = vec![0u64; centers.len()];
    for i in 0..n {
        if let Some(t) = totals.get_mut(assign[i]) {
            *t += u64::from(weights[i]);
        }
    }
    let mut out: Vec<Cluster> = centers
        .into_iter()
        .zip(totals)
        .filter(|(_, weight)| *weight > 0)
        .map(|(lab, weight)| Cluster { lab, weight })
        .collect();
    out.sort_by(|x, y| y.weight.cmp(&x.weight).then(x.lab.cmp(&y.lab)));
    out
}

#[cfg(test)]
mod tests;
