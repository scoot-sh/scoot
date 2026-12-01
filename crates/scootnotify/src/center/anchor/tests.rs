//! Opening under the bell: present, absent, on another output, on the
//! other edge, off its output, near either side of the output, on a
//! scaled output with an offset origin.

use super::*;

fn spot(output: &str, origin: (i32, i32), bell_x: i32) -> BellSpot {
    BellSpot {
        output: Some(output.to_owned()),
        origin,
        size: Some((1920, 1080)),
        bar: (origin.0 + 12, origin.1 + 12, 1896, 28),
        bell: (origin.0 + bell_x, origin.1 + 12, 36, 28),
    }
}

fn place(output: Option<&str>) -> Place<'_> {
    Place {
        output,
        one_output: false,
        edge: Edge::Top,
        side: Side::Right,
        margin: 12,
        width: 400,
    }
}

#[test]
fn the_panel_centers_under_the_bell_on_its_output() {
    // A bell in the middle of the bar: the panel's center is the bell's.
    let spots = [spot("DP-1", (0, 0), 900)];
    let m = side_margin(&spots, &place(Some("DP-1"))).expect("a bell");
    let bell = 900 + 18;
    assert_eq!(1920 - m - 400 / 2, bell as u32, "centered under it");
    // Left-anchored, the same place from the other side.
    let left = side_margin(
        &spots,
        &Place {
            side: Side::Left,
            ..place(Some("DP-1"))
        },
    )
    .expect("a bell");
    assert_eq!(left + 400 / 2, bell as u32);
}

#[test]
fn a_bell_near_an_edge_keeps_the_configured_margin() {
    let right = [spot("DP-1", (0, 0), 1860)];
    assert_eq!(side_margin(&right, &place(Some("DP-1"))), Some(12));
    let left = [spot("DP-1", (0, 0), 20)];
    assert_eq!(
        side_margin(&left, &place(Some("DP-1"))),
        Some(1920 - 12 - 400),
        "held a margin from the left side"
    );
}

#[test]
fn no_bell_is_the_configured_corner() {
    assert_eq!(side_margin(&[], &place(Some("DP-1"))), None);
    assert_eq!(
        side_margin(
            &[],
            &Place {
                one_output: true,
                ..place(None)
            }
        ),
        None
    );
}

#[test]
fn the_bell_on_another_output_is_not_used() {
    let spots = [spot("DP-1", (0, 0), 900), spot("HDMI-A-1", (1920, 0), 300)];
    // On HDMI-A-1: its own bell, in its own coordinates.
    let m = side_margin(&spots, &place(Some("HDMI-A-1"))).expect("its bell");
    assert_eq!(1920 - m - 200, 318);
    // An output with no bell: the corner, never the other output's bell.
    assert_eq!(side_margin(&spots, &place(Some("eDP-1"))), None);
    // Not knowing the output among several: the corner.
    assert_eq!(side_margin(&spots, &place(None)), None);
    // One output, one bell: that one.
    let one = [spot("DP-1", (0, 0), 900)];
    assert!(
        side_margin(
            &one,
            &Place {
                one_output: true,
                ..place(None)
            }
        )
        .is_some()
    );
}

#[test]
fn a_bell_on_the_other_edge_or_off_its_output_is_not_used() {
    let mut bottom = spot("DP-1", (0, 0), 900);
    bottom.bar.1 = 1040;
    bottom.bell.1 = 1040;
    assert_eq!(side_margin(&[bottom.clone()], &place(Some("DP-1"))), None);
    assert!(
        side_margin(
            &[bottom],
            &Place {
                edge: Edge::Bottom,
                ..place(Some("DP-1"))
            }
        )
        .is_some(),
        "a bottom bar's bell for a panel on the bottom edge"
    );
    let stale = [spot("DP-1", (0, 0), 5000)];
    assert_eq!(side_margin(&stale, &place(Some("DP-1"))), None);
    let negative = [spot("DP-1", (0, 0), -500)];
    assert_eq!(side_margin(&negative, &place(Some("DP-1"))), None);
    // An older bar that reports no output size.
    let mut sizeless = spot("DP-1", (0, 0), 900);
    sizeless.size = None;
    assert_eq!(side_margin(&[sizeless], &place(Some("DP-1"))), None);
    // An output too narrow to move the panel on.
    let mut narrow = spot("DP-1", (0, 0), 100);
    narrow.size = Some((410, 1080));
    assert_eq!(side_margin(&[narrow], &place(Some("DP-1"))), None);
    // Extreme numbers neither panic nor wrap.
    let mut huge = spot("DP-1", (i32::MIN, i32::MIN), 0);
    huge.size = Some((u32::MAX, u32::MAX));
    let _ = side_margin(&[huge], &place(Some("DP-1")));
}

#[test]
fn a_scaled_output_below_another_with_a_bottom_bar_is_measured_in_its_own_logical_pixels() {
    // 2560x1600 at 1.5 is 1707x1067 logical, stacked under a 1920x1080
    // output: the bar reports global logical pixels, so the origin comes
    // off both axes and the scale never enters.
    let spot = BellSpot {
        output: Some("eDP-1".to_owned()),
        origin: (0, 1080),
        size: Some((1707, 1067)),
        bar: (12, 1080 + 1067 - 12 - 28, 1683, 28),
        bell: (1300, 1080 + 1067 - 12 - 28, 36, 28),
    };
    let at = Place {
        edge: Edge::Bottom,
        ..place(Some("eDP-1"))
    };
    let m = side_margin(std::slice::from_ref(&spot), &at).expect("its bell");
    assert_eq!(1707 - m - 400 / 2, 1300 + 18, "centered under it");
    // The same bar read as on the top edge is the other edge's: the corner.
    assert_eq!(side_margin(&[spot], &place(Some("eDP-1"))), None);
}

#[test]
fn a_clicked_bell_centers_the_panel_with_the_same_arithmetic() {
    let at = place(Some("DP-1"));
    let bell = BellAt::new(918, 1920).expect("a bell");
    let from_spot = side_margin(&[spot("DP-1", (0, 0), 900)], &at);
    assert_eq!(side_margin_at(bell, &at), from_spot);
    assert_eq!(
        side_margin_at(BellAt::new(1910, 1920).unwrap(), &at),
        Some(12)
    );
    assert_eq!(
        side_margin_at(BellAt::new(5, 410).unwrap(), &at),
        None,
        "too narrow"
    );
    assert_eq!(BellAt::parse("918,1920"), Some(bell));
    assert_eq!(BellAt::parse(" 0 , 1"), BellAt::new(0, 1));
    for bad in [
        "",
        "918",
        "1921,1920",
        "5,0",
        "-1,10",
        "a,b",
        "1,2,3",
        "1,4294967296",
    ] {
        assert_eq!(BellAt::parse(bad), None, "{bad:?}");
        assert_eq!(BellAt::from_env(Some(std::ffi::OsStr::new(bad))), None);
    }
    assert_eq!(BELL_ENV, "SCOOTNOTIFY_BELL", "the name the bar sets");
    assert_eq!(BellAt::from_env(None), None);
    assert_eq!(
        BellAt::from_env(Some(std::ffi::OsStr::new("918,1920"))),
        Some(bell)
    );
    {
        use std::os::unix::ffi::OsStrExt;
        assert_eq!(
            BellAt::from_env(Some(std::ffi::OsStr::from_bytes(b"\xff,1"))),
            None
        );
    }
}
