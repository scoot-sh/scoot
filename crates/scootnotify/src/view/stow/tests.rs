//! The bell's point from the stack: one output, the bar on the stack's
//! edge, an older bar, and a report that cannot be right.

use super::*;

fn spot() -> BellSpot {
    BellSpot {
        output: Some("DP-1".to_owned()),
        origin: (1920, 0),
        size: Some((1600, 900)),
        bar: (1928, 6, 1584, 28),
        bell: (3400, 6, 36, 28),
    }
}

fn top_right() -> Placement<'static> {
    Placement {
        output: None,
        one_output: true,
        anchor: Anchor::TopRight,
        margin: [10, 10, 10, 10],
        surface: (380, 200),
    }
}

#[test]
fn a_top_right_stack_under_a_top_bar_finds_the_bell_above_it() {
    let (x, y) = bell_point(&[spot()], &top_right()).expect("one output, one bar");
    // Surface left: 1600 - 10 - 380 = 1210; top: 6 + 28 + 10 = 44.
    // Bell center: 3400 - 1920 + 18 = 1498, 6 + 14 = 20.
    assert_eq!((x, y), (1498.0 - 1210.0, 20.0 - 44.0));
}

#[test]
fn a_named_output_picks_its_own_bar_and_several_unnamed_find_none() {
    let mut other = spot();
    other.output = Some("HDMI-A-1".to_owned());
    other.origin = (0, 0);
    other.bell = (1400, 6, 36, 28);
    let spots = [other, spot()];
    let named = Placement {
        output: Some("DP-1"),
        one_output: false,
        ..top_right()
    };
    assert!(bell_point(&spots, &named).is_some());
    let unnamed = Placement {
        one_output: false,
        ..top_right()
    };
    assert_eq!(
        bell_point(&spots, &unnamed),
        None,
        "which output is a guess"
    );
    let gone = Placement {
        output: Some("eDP-1"),
        ..top_right()
    };
    assert_eq!(bell_point(&spots, &gone), None);
}

#[test]
fn a_bar_on_the_other_edge_or_one_that_does_not_report_its_size_finds_none() {
    let bottom = Placement {
        anchor: Anchor::BottomRight,
        ..top_right()
    };
    assert_eq!(bell_point(&[spot()], &bottom), None);
    let mut old = spot();
    old.size = None;
    assert_eq!(bell_point(&[old], &top_right()), None);
}

#[test]
fn a_bottom_bar_and_stack_find_the_bell_below() {
    let mut low = spot();
    low.bar = (1928, 866, 1584, 28);
    low.bell = (3400, 866, 36, 28);
    let at = Placement {
        anchor: Anchor::BottomLeft,
        ..top_right()
    };
    let (x, y) = bell_point(&[low], &at).expect("both at the bottom");
    // Surface left 10; top: 866 - 10 - 200 = 656. Bell 1498, 880.
    assert_eq!((x, y), (1498.0 - 10.0, 880.0 - 656.0));
    assert!(y > 200.0, "below the surface");
}

#[test]
fn a_bell_outside_its_output_finds_none() {
    let mut far = spot();
    far.bell = (i32::MAX, 6, u32::MAX, 28);
    assert_eq!(bell_point(&[far], &top_right()), None);
    let mut none = spot();
    none.size = Some((0, 0));
    assert_eq!(bell_point(&[none], &top_right()), None);
}
