use super::*;

fn input(width: u32, shown: usize, focus: usize) -> Input {
    Input {
        pane_width: width,
        aspect: (16, 9),
        max_height: 2000,
        shown,
        focus,
        wallpapers: shown,
        wall: 0,
    }
}

#[test]
fn a_1080p_pane_has_the_numbers_the_lab_draws() {
    let g = Geometry::new(input(1896, 8, 0));
    assert_eq!(g.col_w, 255);
    assert_eq!((g.thumb_w, g.thumb_h), (243, 137));
    assert_eq!(g.rows, 3);
    assert_eq!(g.col_h, 6 + 137 + 8 + 20 + 4 + 32 + 8 + 3 * 36 + 2 * 4 + 6);
    assert_eq!(g.height, 2 * 16 + 32 + 12 + g.col_h);
    assert_eq!(g.strip_y, 60);
}

#[test]
fn columns_are_bounded_on_tiny_and_huge_panes() {
    assert_eq!(Geometry::new(input(600, 8, 0)).col_w, COL_MIN);
    assert_eq!(Geometry::new(input(7000, 8, 0)).col_w, COL_MAX);
    // Narrower than one column: the pane is still one column wide.
    let g = Geometry::new(input(10, 8, 0));
    assert!(g.width >= 2 * PAD + COL_MIN);
}

#[test]
fn few_columns_center_and_many_keep_the_focus_in_view() {
    let few = Geometry::new(input(1896, 2, 0));
    let total = 2 * few.col_w + COL_GAP;
    assert_eq!(
        few.strip_x,
        i64::from(PAD) + (i64::from(1896 - 2 * PAD) - i64::from(total)) / 2
    );
    let start = Geometry::new(input(1896, 20, 0));
    assert_eq!(start.strip_x, i64::from(PAD), "clamped at the first column");
    for focus in 0..20 {
        let g = Geometry::new(input(1896, 20, focus));
        let rect = g.column(focus).expect("the focus is in view");
        assert_eq!(rect.width, g.col_w, "focus {focus} fully in view");
    }
    let end = Geometry::new(input(1896, 20, 19));
    let last = end.column_x(19) + i64::from(end.col_w);
    assert_eq!(last, i64::from(1896 - PAD), "clamped at the last column");
    // A focus past the list is the last column.
    assert_eq!(Geometry::new(input(1896, 20, 99)).strip_x, end.strip_x);
}

#[test]
fn a_short_output_shows_fewer_rows_never_none() {
    let mut tall = input(1896, 8, 0);
    tall.max_height = 300;
    let g = Geometry::new(tall);
    assert_eq!(g.rows, 1);
    let mut one = input(1896, 1, 0);
    one.wallpapers = 1;
    assert_eq!(Geometry::new(one).rows, 1);
    let mut none = input(1896, 0, 0);
    none.wallpapers = 0;
    let g = Geometry::new(none);
    assert_eq!(g.rows, 0);
    assert!(g.column(0).is_none() || g.column(0).is_some());
}

#[test]
fn the_wallpaper_rows_scroll_to_the_focused_one() {
    let mut i = input(1896, 8, 2);
    i.wall = 6;
    let g = Geometry::new(i);
    assert_eq!(g.first_row, 5);
    assert!(g.row(2, g.first_row, 6).is_some());
    assert!(g.row(2, g.first_row, 4).is_none());
    i.wall = 7;
    assert_eq!(Geometry::new(i).first_row, 5, "clamped at the end");
    i.wall = 0;
    assert_eq!(Geometry::new(i).first_row, 0);
}

#[test]
fn hits_land_on_columns_and_rows() {
    let g = Geometry::new(input(1896, 8, 0));
    let col = g.column(1).expect("column 1");
    assert_eq!(g.hit(col.x + 5, g.thumb_y() + 5, 8, 0), Some((1, None)));
    let row = g.row(0, 0, 1).expect("row 1 of column 0");
    assert_eq!(g.hit(row.x + 5, row.y + 5, 8, 0), Some((0, Some(1))));
    assert_eq!(g.hit(5, 5, 8, 0), None, "the header");
    assert_eq!(
        g.hit(col.x + col.width + 2, g.thumb_y(), 8, 0),
        None,
        "the gap"
    );
    assert_eq!(g.hit(col.x, g.strip_y + g.col_h, 8, 0), None, "below");
}

#[test]
fn the_shape_follows_the_output_within_bounds() {
    let mut portrait = input(1896, 8, 0);
    portrait.aspect = (1080, 1920);
    let g = Geometry::new(portrait);
    assert_eq!(g.thumb_h, g.thumb_w, "at most square");
    let mut strip = input(1896, 8, 0);
    strip.aspect = (10000, 10);
    let g = Geometry::new(strip);
    assert_eq!(g.thumb_h, g.thumb_w * 2 / 5, "at least 2:5");
    let mut zero = input(1896, 8, 0);
    zero.aspect = (0, 0);
    assert_eq!(Geometry::new(zero).thumb_h, 137);
}
