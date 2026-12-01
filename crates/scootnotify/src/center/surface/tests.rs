use super::{Spec, edge_margin, margins, moved_available};
use crate::config::{Edge, Side};
use scootui::paint::Pad;

fn spec(edge: Edge, side: Side, margin: u32, pad: Pad) -> Spec {
    Spec {
        width: 400,
        edge,
        side,
        margin,
        output: None,
        pad,
        side_margin: None,
    }
}

#[test]
fn a_known_free_height_moves_by_what_the_edge_margin_moved() {
    // Probed under a 12 px margin: 40 px of margin leaves 28 fewer.
    assert_eq!(moved_available(800, 12, 40), 772);
    assert_eq!(moved_available(772, 40, 12), 800, "and back");
    assert_eq!(moved_available(800, 12, 12), 800);
}

#[test]
fn an_unknown_free_height_stays_unknown_and_a_known_one_never_reads_as_unknown() {
    assert_eq!(moved_available(0, 12, 40), 0, "0 is unknown: nothing caps");
    assert_eq!(moved_available(0, 40, 0), 0);
    assert_eq!(moved_available(20, 0, 128), 1, "never 0, never wraps");
    assert_eq!(moved_available(u32::MAX, 128, 0), u32::MAX, "saturates");
}

#[test]
fn the_edge_margin_is_the_bars_edges_with_the_shadow_room_out() {
    let pad = Pad {
        top: 4,
        right: 6,
        bottom: 10,
        left: 6,
    };
    let top = spec(Edge::Top, Side::Right, 12, pad);
    assert_eq!(margins(&top), [8, 6, 0, 0]);
    assert_eq!(edge_margin(&top), 8);
    let bottom = spec(Edge::Bottom, Side::Left, 12, pad);
    assert_eq!(margins(&bottom), [0, 0, 2, 6]);
    assert_eq!(edge_margin(&bottom), 2);
    let deep = spec(Edge::Bottom, Side::Left, 4, pad);
    assert_eq!(edge_margin(&deep), 0, "room past the margin is no margin");
}
