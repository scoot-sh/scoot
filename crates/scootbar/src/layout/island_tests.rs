//! The section capsules' layouts: [`arrange_padded`] (`bar.shape =
//! "islands"`) and [`arrange_island`] (`bar.shape = "island"`).

use super::{Section, arrange, arrange_island, arrange_padded};
use crate::paint::Span;

use Section::{Center as C, Left as L, Right as R};

/// Each module's `(x, width)`, and each section's capsule.
type Padded = (Vec<(u32, u32)>, [(u32, u32); 3]);

fn padded(sections: &[Section], widths: &[u32], spacing: u32, pad: u32, bar: u32) -> Padded {
    let mut out = vec![Span::default(); sections.len()];
    let islands = arrange_padded(sections, widths, &[], spacing, 0, pad, bar, &mut out);
    (
        out.iter().map(|s| (s.x, s.width)).collect(),
        islands.map(|s| (s.x, s.width)),
    )
}

fn island(
    sections: &[Section],
    widths: &[u32],
    spacing: u32,
    pad: u32,
    gap: u32,
    bar: u32,
) -> (Vec<(u32, u32)>, (u32, u32)) {
    let mut out = vec![Span::default(); sections.len()];
    let capsule = arrange_island(sections, widths, &[], spacing, pad, gap, bar, &mut out);
    (
        out.iter().map(|s| (s.x, s.width)).collect(),
        (capsule.x, capsule.width),
    )
}

#[test]
fn no_padding_is_exactly_the_span_layout() {
    // Every small layout, every edge: the padded core with no pad places
    // every module where `arrange` does.
    let all = [L, C, R];
    for a in all {
        for b in all {
            for c in all {
                let mut sections = [a, b, c];
                sections.sort_by_key(|s| *s as usize);
                for widths in [[10, 0, 30], [400, 300, 500], [0, 0, 0], [1, 2, 3]] {
                    for edge in [0, 7, 600] {
                        let mut plain = [Span::default(); 3];
                        let mut core = [Span::default(); 3];
                        arrange(&sections, &widths, &[2, 0, 1], 4, edge, 1000, &mut plain);
                        arrange_padded(&sections, &widths, &[2, 0, 1], 4, edge, 0, 1000, &mut core);
                        assert_eq!(plain, core, "{sections:?} {widths:?} edge {edge}");
                    }
                }
            }
        }
    }
}

#[test]
fn each_section_is_its_own_padded_capsule() {
    let (spans, islands) = padded(&[L, L, C, R], &[10, 20, 30, 40], 5, 6, 1000);
    // Left: from the bar's end, its first module `pad` in.
    assert_eq!(spans[0], (6, 10));
    assert_eq!(spans[1], (21, 20));
    assert_eq!(islands[0], (0, 6 + 10 + 5 + 20 + 6));
    // Center: the capsule (30 + 12) centered whole.
    assert_eq!(islands[1], (479, 42));
    assert_eq!(spans[2], (485, 30));
    // Right: the capsule ends at the bar's end.
    assert_eq!(islands[2], (1000 - 52, 52));
    assert_eq!(spans[3], (954, 40));
}

#[test]
fn a_section_that_shows_nothing_has_no_capsule() {
    let (_, islands) = padded(&[L, C, R], &[10, 0, 40], 0, 6, 1000);
    assert_eq!(islands[1].1, 0);
    let (_, islands) = padded(&[], &[], 0, 6, 1000);
    assert_eq!(islands, [(0, 0); 3]);
}

#[test]
fn crowded_capsules_never_overlap_or_pass_the_bar() {
    for bar in [0, 1, 20, 50, 100, 300] {
        let (spans, islands) = padded(&[L, C, R], &[60, 60, 60], 4, 8, bar);
        let shown: Vec<_> = islands.iter().filter(|s| s.1 > 0).collect();
        for pair in shown.windows(2) {
            assert!(pair[0].0 + pair[0].1 <= pair[1].0, "bar {bar}: {islands:?}");
        }
        for (x, w) in islands.iter().chain(&spans) {
            assert!(x + w <= bar, "bar {bar}: {islands:?} {spans:?}");
        }
    }
}

#[test]
fn one_island_packs_the_sections_in_order_and_centers_the_run() {
    // 10 + 5 + 20 | 12 | 30 | 12 | 40, padded 6 each end: 141.
    let (spans, capsule) = island(&[L, L, C, R], &[10, 20, 30, 40], 5, 6, 12, 1001);
    assert_eq!(capsule, (430, 141));
    assert_eq!(spans, [(436, 10), (451, 20), (483, 30), (525, 40)]);
}

#[test]
fn one_island_gaps_only_sections_that_show_something() {
    // The center shows nothing: one section gap, not two.
    let (spans, capsule) = island(&[L, C, R], &[10, 0, 40], 0, 0, 12, 100);
    assert_eq!(capsule, (19, 62));
    assert_eq!(spans[0], (19, 10));
    assert_eq!(spans[2], (41, 40));
    // Nothing at all: no capsule.
    let (_, capsule) = island(&[L, R], &[0, 0], 0, 6, 12, 100);
    assert_eq!(capsule.1, 0);
}

#[test]
fn one_island_wider_than_the_bar_starts_at_its_end_and_is_cut() {
    let (spans, capsule) = island(&[L, C, R], &[60, 60, 60], 0, 4, 12, 100);
    assert_eq!(capsule, (0, 100));
    assert_eq!(spans[0], (4, 60));
    assert_eq!(spans[1], (76, 24));
    assert_eq!(spans[2], (100, 0));
    // Saturating sizes: no panic, all inside the bar.
    let (spans, capsule) = island(
        &[L, R],
        &[u32::MAX, u32::MAX],
        u32::MAX,
        u32::MAX,
        u32::MAX,
        50,
    );
    assert!(capsule.0 + capsule.1 <= 50);
    assert!(spans.iter().all(|(x, w)| x + w <= 50));
}
