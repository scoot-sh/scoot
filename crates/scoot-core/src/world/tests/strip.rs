//! `World::active_strip`: the read a bar's column minimap and scoot's
//! `columns` event are built from.

use super::*;
use crate::{Action, Horizontal, StripColumn};

fn strip(world: &World) -> (crate::Strip, Vec<StripColumn>) {
    let mut columns = Vec::new();
    let strip = world
        .active_strip(OutputId(1), &mut columns)
        .expect("output is known");
    (strip, columns)
}

#[test]
fn an_empty_strip_has_no_columns_and_no_focus() {
    let world = world();
    let (strip, columns) = strip(&world);
    assert!(columns.is_empty());
    assert_eq!(strip.focused, None);
    assert_eq!(strip.workspace, 0);
    assert_eq!(strip.view_x, 0);
    // 1000 wide less the 10 gap at each side.
    assert_eq!(strip.view_width, 980);
}

#[test]
fn an_unknown_output_is_none_and_clears_the_buffer() {
    let world = world();
    let mut columns = vec![StripColumn {
        x: 1,
        width: 2,
        windows: 3,
        window: WindowId(4),
    }];
    assert_eq!(world.active_strip(OutputId(9), &mut columns), None);
    assert!(columns.is_empty());
}

#[test]
fn columns_match_where_arrange_places_them() {
    let mut world = world();
    for id in 1..=3 {
        open(&mut world, id);
    }
    world.handle_action(Action::CycleColumnWidth);
    let (strip, columns) = strip(&world);
    assert_eq!(columns.len(), 3);
    assert_eq!(strip.focused, Some(2));
    // Every column's width and strip position agree with the placement:
    // screen x = usable x (0) + gap + strip x - view.
    for (column, id) in columns.iter().zip(1..=3) {
        let rect = placement(&world, id).rect;
        assert_eq!(column.width, rect.w, "window {id}");
        assert_eq!(10 + column.x - strip.view_x, rect.x, "window {id}");
        assert_eq!(column.windows, 1);
        assert_eq!(column.window, WindowId(id));
    }
    // Laid end to end with the gap between, as `layout::starts` walks them.
    let (starts, _) = crate::layout::starts(columns.iter().map(|c| c.width), 10);
    assert_eq!(columns.iter().map(|c| c.x).collect::<Vec<_>>(), starts);
}

#[test]
fn a_stacked_column_counts_its_windows() {
    let mut world = world();
    for id in 1..=3 {
        open(&mut world, id);
    }
    world.handle_action(Action::ConsumeOrExpel(Horizontal::Left));
    let (strip, columns) = strip(&world);
    assert_eq!(columns.len(), 2);
    assert_eq!(columns.iter().map(|c| c.windows).sum::<usize>(), 3);
    let focused = columns[strip.focused.expect("focused")];
    assert_eq!(focused.windows, 2);
    // The stacked column names the window focus lands on in it.
    assert_eq!(Some(focused.window), world.focused_window());
}

#[test]
fn the_view_follows_the_scroll() {
    let mut world = world();
    for id in 1..=3 {
        open(&mut world, id);
    }
    let (scrolled, _) = strip(&world);
    assert!(scrolled.view_x > 0, "three half columns scroll");
    world.handle_action(Action::FocusColumn(Horizontal::Left));
    world.handle_action(Action::FocusColumn(Horizontal::Left));
    let (home, _) = strip(&world);
    assert_eq!(home.view_x, 0);
    assert_eq!(home.focused, Some(0));
}

#[test]
fn a_fullscreen_column_is_the_whole_output_wide() {
    let mut world = world();
    open(&mut world, 1);
    open(&mut world, 2);
    world.handle_event(Event::FullscreenRequested {
        id: WindowId(2),
        fullscreen: true,
    });
    let (_, columns) = strip(&world);
    assert_eq!(columns[1].width, SCREEN.w);
}

/// `World::window_column`: a window's column and its strip's column count,
/// what the window switcher shows beside each window.
#[test]
fn window_column_names_the_column_and_the_strip_length() {
    let mut world = world();
    assert_eq!(world.window_column(WindowId(1)), None, "unknown window");
    for id in 1..=3 {
        open(&mut world, id);
    }
    for id in 1..=3u64 {
        assert_eq!(
            world.window_column(WindowId(id)),
            Some((Some(id as usize - 1), 3)),
            "window {id}"
        );
    }
    world.handle_action(Action::ToggleFloating);
    // The focused window (3) floated: no column, and the strip is down to two.
    assert_eq!(world.window_column(WindowId(3)), Some((None, 2)));
    assert_eq!(world.window_column(WindowId(1)), Some((Some(0), 2)));
}
