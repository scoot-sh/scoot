//! Weights and clustering: the regions, exact means, determinism, and the
//! degenerate inputs (empty, one color, one pixel).

use super::{BAR_WEIGHT, EDGE_WEIGHT, K, band, cluster, mean, weight};

#[test]
fn band_is_a_ceiling_percentage_of_at_least_one() {
    assert_eq!(band(1, 4), 1);
    assert_eq!(band(144, 4), 6);
    assert_eq!(band(256, 4), 11);
    assert_eq!(band(100, 3), 3);
    assert_eq!(band(0, 4), 1);
}

#[test]
fn weights_favor_the_bar_band_then_the_edges() {
    let (w, h) = (100, 100);
    // Top rows: the bar band, corners included.
    assert_eq!(weight(0, 0, w, h), BAR_WEIGHT);
    assert_eq!(weight(50, 3, w, h), BAR_WEIGHT);
    // Just under the band, in the middle: the center.
    assert_eq!(weight(50, 4, w, h), 1);
    // Left, right and bottom edges.
    assert_eq!(weight(0, 50, w, h), EDGE_WEIGHT);
    assert_eq!(weight(2, 50, w, h), EDGE_WEIGHT);
    assert_eq!(weight(3, 50, w, h), 1);
    assert_eq!(weight(97, 50, w, h), EDGE_WEIGHT);
    assert_eq!(weight(96, 50, w, h), 1);
    assert_eq!(weight(50, 99, w, h), EDGE_WEIGHT);
    // A single pixel is all bar band.
    assert_eq!(weight(0, 0, 1, 1), BAR_WEIGHT);
}

#[test]
fn nothing_in_nothing_out() {
    assert!(cluster(&[], &[]).is_empty());
}

#[test]
fn one_color_is_one_cluster_holding_all_the_weight() {
    let labs = vec![[5000, 100, -200]; 64];
    let weights = vec![2; 64];
    let out = cluster(&labs, &weights);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].lab, [5000, 100, -200]);
    assert_eq!(out[0].weight, 128);
}

#[test]
fn two_colors_split_cleanly_heaviest_first() {
    let mut labs = vec![[2000, 0, 0]; 30];
    labs.extend(vec![[8000, 500, 500]; 10]);
    let mut weights = vec![1; 30];
    weights.extend(vec![4; 10]);
    let out = cluster(&labs, &weights);
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].lab, [8000, 500, 500]);
    assert_eq!(out[0].weight, 40);
    assert_eq!(out[1].lab, [2000, 0, 0]);
    assert_eq!(out[1].weight, 30);
}

#[test]
fn means_round_half_up_exactly() {
    assert_eq!(mean(3, 2), 2);
    assert_eq!(mean(-3, 2), -1);
    assert_eq!(mean(-4, 3), -1);
    assert_eq!(mean(5, 3), 2);
    assert_eq!(mean(0, 7), 0);
}

#[test]
fn many_colors_make_at_most_k_clusters_deterministically() {
    let mut state = 0x1234_5678u32;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state
    };
    let labs: Vec<[i32; 3]> = (0..4000)
        .map(|_| {
            [
                (next() % 10001) as i32,
                (next() % 6001) as i32 - 3000,
                (next() % 6001) as i32 - 3000,
            ]
        })
        .collect();
    let weights: Vec<u32> = (0..4000).map(|i| 1 + (i % 4) as u32).collect();
    let first = cluster(&labs, &weights);
    let second = cluster(&labs, &weights);
    assert_eq!(first, second);
    assert_eq!(first.len(), K);
    let total: u64 = weights.iter().map(|&w| u64::from(w)).sum();
    assert_eq!(first.iter().map(|c| c.weight).sum::<u64>(), total);
    for pair in first.windows(2) {
        assert!(pair[0].weight >= pair[1].weight);
    }
}
