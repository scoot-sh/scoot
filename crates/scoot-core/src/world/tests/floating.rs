//! Floating: where a floating window goes, what it does to the strip (nothing
//! but take or give back its column), focus between the two layers, and how
//! it travels and interacts with fullscreen.
//!
//! The screen is the shared 1000x600 with a 10px gap: a 980x580 usable area
//! at (10, 10), half-width columns 485px wide.

use super::*;
use crate::{Action, Horizontal, Size, Vertical};

const BAR: Rect = Rect::new(0, 30, 1000, 570);

fn float_on_map(world: &mut World, id: u64) {
    world.handle_event(Event::FloatingRequested {
        id: WindowId(id),
        floating: true,
        size: None,
    });
}

fn draw(world: &mut World, id: u64, w: i32, h: i32) {
    world.handle_event(Event::FrameObserved {
        id: WindowId(id),
        requested: Size::default(),
        actual: Size::new(w, h),
    });
}

fn with_parent(parent: u64) -> WindowInfo {
    WindowInfo {
        parent: Some(WindowId(parent)),
        ..WindowInfo::default()
    }
}

/// Every tiled placement, as (id, rect, visible): what "the strip" looks like.
fn strip(world: &World) -> Vec<(WindowId, Rect, bool)> {
    world
        .arrange()
        .placements
        .iter()
        .filter(|p| !p.floating)
        .map(|p| (p.id, p.rect, p.visible))
        .collect()
}

/// The ids of the focused workspace's floating layer, bottom first.
fn floating_stack(world: &World) -> Vec<u64> {
    world.outputs[world.focused_output]
        .active_workspace()
        .floating
        .iter()
        .map(|id| id.0)
        .collect()
}

/// A world with columns 1..=n open and the strip focus on `focus`.
fn strip_of(n: u64, focus: u64) -> World {
    let mut world = world();
    for id in 1..=n {
        open(&mut world, id);
        draw(&mut world, id, 485, 580);
    }
    world.handle_action(Action::FocusWindowId(WindowId(focus)));
    world
}

#[test]
fn a_window_floating_as_it_maps_leaves_the_strip_exactly_as_it_was() {
    // Five columns, the second focused and the view scrolled to it: the new
    // window goes in right of it and scrolls the strip, and floating it must
    // put both focus and scroll back.
    for focus in 1..=5 {
        let mut world = strip_of(5, focus);
        let before = strip(&world);
        let focused_before = focused(&world);
        open(&mut world, 9);
        assert_ne!(strip(&world), before, "the column went in first");
        float_on_map(&mut world, 9);
        assert_eq!(strip(&world), before, "strip changed (focus was {focus})");
        assert_eq!(focused(&world), Some(9), "the dialog has focus");
        world.handle_action(Action::ToggleFloatingFocus);
        assert_eq!(focused(&world), focused_before);
        assert_eq!(strip(&world), before);
    }
    // The focused column at the view's right edge with more to its right:
    // the new column scrolls the strip, and floating it scrolls it back.
    let mut world = strip_of(5, 1);
    world.handle_action(Action::FocusWindowId(WindowId(2)));
    let before = strip(&world);
    open(&mut world, 9);
    assert_ne!(strip(&world), before, "the column went in first");
    float_on_map(&mut world, 9);
    assert_eq!(strip(&world), before, "the strip stayed scrolled");
}

#[test]
fn a_floating_window_is_invisible_until_it_draws_then_centred() {
    let mut world = strip_of(2, 1);
    open(&mut world, 9);
    float_on_map(&mut world, 9);
    let placed = placement(&world, 9);
    assert!(placed.floating);
    assert!(
        !placed.visible,
        "nothing to show before a frame: {placed:?}"
    );
    assert_eq!(placed.requested, None, "the window chooses its own size");
    draw(&mut world, 9, 300, 200);
    let placed = placement(&world, 9);
    assert!(placed.visible);
    // Centred on the usable area (the whole screen here): (500, 300).
    assert_eq!(placed.rect, Rect::new(350, 200, 300, 200));
    assert_eq!(placed.requested, None);
    // It keeps its centre as it resizes itself.
    draw(&mut world, 9, 400, 100);
    assert_eq!(placement(&world, 9).rect, Rect::new(300, 250, 400, 100));
}

#[test]
fn an_initial_size_places_it_before_it_draws_and_is_asked_for() {
    let mut world = strip_of(1, 1);
    open(&mut world, 9);
    world.handle_event(Event::FloatingRequested {
        id: WindowId(9),
        floating: true,
        size: Some(Size::new(600, 400)),
    });
    let placed = placement(&world, 9);
    assert!(placed.visible);
    assert_eq!(placed.rect, Rect::new(200, 100, 600, 400));
    assert_eq!(placed.requested, Some(Size::new(600, 400)));
    // A size past the usable area is clamped to it, both in the rect and in
    // what is asked for; a zero or negative size asks for nothing.
    let mut world = strip_of(1, 1);
    open(&mut world, 9);
    world.handle_event(Event::FloatingRequested {
        id: WindowId(9),
        floating: true,
        size: Some(Size::new(5000, i32::MAX)),
    });
    assert_eq!(placement(&world, 9).requested, Some(Size::new(1000, 600)));
    assert_eq!(placement(&world, 9).rect, SCREEN);
    let mut world = strip_of(1, 1);
    open(&mut world, 9);
    world.handle_event(Event::FloatingRequested {
        id: WindowId(9),
        floating: true,
        size: Some(Size::new(0, -5)),
    });
    assert_eq!(placement(&world, 9).requested, None);
    // Zero on one axis only is as unusable: the window would be asked to be
    // one pixel wide or tall.
    for size in [Size::new(600, 0), Size::new(0, 400)] {
        let mut world = strip_of(1, 1);
        open(&mut world, 9);
        world.handle_event(Event::FloatingRequested {
            id: WindowId(9),
            floating: true,
            size: Some(size),
        });
        assert_eq!(placement(&world, 9).requested, None, "{size:?}");
    }
}

#[test]
fn a_dialog_is_centred_on_its_parent() {
    let mut world = strip_of(2, 1);
    let parent = placement(&world, 1).rect;
    open_with(&mut world, 9, with_parent(1));
    float_on_map(&mut world, 9);
    draw(&mut world, 9, 200, 100);
    let placed = placement(&world, 9).rect;
    assert_eq!(
        (placed.x + placed.w / 2, placed.y + placed.h / 2),
        (parent.x + parent.w / 2, parent.y + parent.h / 2),
        "{placed:?} not centred on {parent:?}"
    );
    // A parent that is not visible (scrolled away) or unknown centres it on
    // the output instead.
    let mut world = strip_of(6, 1);
    world.handle_action(Action::FocusWindowId(WindowId(6)));
    assert!(!placement(&world, 1).visible);
    open_with(&mut world, 9, with_parent(1));
    float_on_map(&mut world, 9);
    draw(&mut world, 9, 200, 100);
    assert_eq!(placement(&world, 9).rect, Rect::new(400, 250, 200, 100));
    let mut world = strip_of(1, 1);
    open_with(&mut world, 9, with_parent(12345));
    float_on_map(&mut world, 9);
    draw(&mut world, 9, 200, 100);
    assert_eq!(placement(&world, 9).rect, Rect::new(400, 250, 200, 100));
}

#[test]
fn a_dialog_of_a_dialog_centres_on_the_first_one() {
    // The first dialog is centred on column 1, the left half of the screen,
    // so it is off the output's centre -- the second must follow it there
    // rather than the usable area.
    let mut world = strip_of(2, 1);
    open_with(&mut world, 8, with_parent(1));
    float_on_map(&mut world, 8);
    draw(&mut world, 8, 400, 300);
    let first = placement(&world, 8).rect;
    assert_ne!(first.x + first.w / 2, 500, "not off centre: {first:?}");
    open_with(&mut world, 9, with_parent(8));
    float_on_map(&mut world, 9);
    draw(&mut world, 9, 100, 50);
    let second = placement(&world, 9).rect;
    assert_eq!(
        (second.x + second.w / 2, second.y + second.h / 2),
        (first.x + first.w / 2, first.y + first.h / 2)
    );
    assert_eq!(floating_stack(&world), vec![8, 9]);
}

#[test]
fn floating_windows_stay_inside_the_usable_area() {
    let mut world = strip_of(1, 1);
    world.handle_event(Event::OutputUsableAreaChanged {
        id: OutputId(1),
        area: BAR,
    });
    open(&mut world, 9);
    float_on_map(&mut world, 9);
    // Taller than the usable area: placed at its full height, and asked to
    // fit from then on.
    draw(&mut world, 9, 300, 900);
    let placed = placement(&world, 9);
    assert_eq!(placed.rect, Rect::new(350, 30, 300, 570));
    assert_eq!(placed.requested, Some(Size::new(300, 570)));
    // The window complies, and the ask sticks rather than going back to
    // "choose your own" (which would let it grow again, every frame).
    draw(&mut world, 9, 300, 570);
    assert_eq!(placement(&world, 9).requested, Some(Size::new(300, 570)));
}

#[test]
fn an_off_centre_parent_near_the_edge_keeps_the_dialog_on_screen() {
    // The parent is the rightmost column, so centring a wide dialog on it
    // would run off the right edge: it is shifted in, not cut.
    let mut world = strip_of(2, 2);
    open_with(&mut world, 9, with_parent(2));
    float_on_map(&mut world, 9);
    draw(&mut world, 9, 900, 100);
    let placed = placement(&world, 9).rect;
    assert!(placed.x >= 0 && placed.right() <= 1000, "{placed:?}");
    assert_eq!(placed.w, 900);
}

#[test]
fn focusing_a_floating_window_raises_it() {
    let mut world = strip_of(1, 1);
    for id in [7, 8, 9] {
        open(&mut world, id);
        float_on_map(&mut world, id);
        draw(&mut world, id, 100 * id as i32, 100);
    }
    assert_eq!(floating_stack(&world), vec![7, 8, 9]);
    world.handle_action(Action::FocusWindowId(WindowId(7)));
    assert_eq!(floating_stack(&world), vec![8, 9, 7]);
    assert_eq!(focused(&world), Some(7));
    // A click the platform reports raises the same way.
    world.handle_event(Event::FocusObserved { id: WindowId(8) });
    assert_eq!(floating_stack(&world), vec![9, 7, 8]);
    let order: Vec<u64> = world.arrange().placements.iter().map(|p| p.id.0).collect();
    assert_eq!(order, vec![1, 9, 7, 8]);
    world.handle_action(Action::FocusWindowId(WindowId(1)));
    assert_eq!(focused(&world), Some(1));
    assert_eq!(floating_stack(&world), vec![9, 7, 8]);
}

#[test]
fn focus_moves_between_the_floating_layer_and_the_strip() {
    let mut world = strip_of(3, 2);
    open(&mut world, 9);
    float_on_map(&mut world, 9);
    draw(&mut world, 9, 100, 100);
    assert_eq!(focused(&world), Some(9));
    world.handle_action(Action::ToggleFloatingFocus);
    assert_eq!(focused(&world), Some(2));
    world.handle_action(Action::ToggleFloatingFocus);
    assert_eq!(focused(&world), Some(9));
    // focus-column leaves the floating layer for the strip's focused
    // column, without stepping, whichever way it points.
    for dir in [Horizontal::Left, Horizontal::Right] {
        world.handle_action(Action::FocusWindowId(WindowId(9)));
        world.handle_action(Action::FocusColumn(dir));
        assert_eq!(focused(&world), Some(2));
    }
    let mut world = strip_of(2, 1);
    let before = world.arrange();
    world.handle_action(Action::ToggleFloatingFocus);
    assert_eq!(world.arrange(), before);
}

#[test]
fn a_workspace_with_only_floating_windows_focuses_them() {
    let mut world = world();
    open(&mut world, 9);
    float_on_map(&mut world, 9);
    assert_eq!(focused(&world), Some(9));
    // The toggle cannot leave: there is no strip to go to.
    world.handle_action(Action::ToggleFloatingFocus);
    assert_eq!(focused(&world), Some(9));
    world.handle_action(Action::FocusColumn(Horizontal::Left));
    assert_eq!(focused(&world), Some(9));
    // It is not an empty workspace: switching away and back keeps it.
    world.handle_action(Action::FocusWorkspace(Vertical::Down));
    assert_eq!(focused(&world), None);
    world.handle_action(Action::FocusWorkspace(Vertical::Up));
    assert_eq!(focused(&world), Some(9));
    assert_eq!(workspace_count(&world), 2);
}

#[test]
fn focus_window_cycles_the_floating_stack() {
    let mut world = strip_of(1, 1);
    for id in [7, 8, 9] {
        open(&mut world, id);
        float_on_map(&mut world, id);
    }
    world.handle_action(Action::FocusWindow(Vertical::Down));
    assert_eq!(floating_stack(&world), vec![8, 9, 7]);
    assert_eq!(focused(&world), Some(7));
    world.handle_action(Action::FocusWindow(Vertical::Down));
    world.handle_action(Action::FocusWindow(Vertical::Down));
    assert_eq!(floating_stack(&world), vec![7, 8, 9]);
    world.handle_action(Action::FocusWindow(Vertical::Up));
    assert_eq!(floating_stack(&world), vec![9, 7, 8]);
    assert_eq!(focused(&world), Some(8));
}

#[test]
fn strip_actions_do_nothing_while_a_floating_window_has_focus() {
    let mut world = strip_of(3, 2);
    open(&mut world, 9);
    float_on_map(&mut world, 9);
    draw(&mut world, 9, 100, 100);
    let before = world.arrange();
    for action in [
        Action::MoveColumn(Horizontal::Left),
        Action::MoveColumn(Horizontal::Right),
        Action::MoveWindow(Vertical::Up),
        Action::ConsumeOrExpel(Horizontal::Left),
        Action::ConsumeOrExpel(Horizontal::Right),
        Action::CycleColumnWidth,
        Action::SetColumnWidth(1),
    ] {
        world.handle_action(action.clone());
        assert_eq!(world.arrange(), before, "{action:?} changed the layout");
    }
}

#[test]
fn toggling_floats_the_focused_column_and_puts_it_back_where_it_was() {
    let mut world = strip_of(4, 2);
    world.handle_action(Action::SetColumnWidth(1));
    let before = strip(&world);
    world.handle_action(Action::ToggleFloating);
    assert!(world.is_floating(WindowId(2)));
    assert_eq!(focused(&world), Some(2), "floating keeps focus");
    // It keeps the size it drew until it draws another: the full-width
    // column it was, clamped to the screen.
    let placed = placement(&world, 2);
    assert!(placed.visible && placed.floating);
    assert_eq!(placed.requested, None);
    world.handle_action(Action::ToggleFloatingFocus);
    assert_eq!(focused(&world), Some(1));
    world.handle_action(Action::FocusWindowId(WindowId(2)));
    world.handle_action(Action::ToggleFloating);
    assert!(!world.is_floating(WindowId(2)));
    assert_eq!(focused(&world), Some(2));
    // Same column order and width; the scroll may differ, the rects'
    // widths and order must not.
    let after = strip(&world);
    let shape = |s: &[(WindowId, Rect, bool)]| -> Vec<(WindowId, i32)> {
        s.iter().map(|(id, rect, _)| (*id, rect.w)).collect()
    };
    assert_eq!(shape(&after), shape(&before));
}

#[test]
fn un_floating_goes_right_of_the_strip_focus() {
    let mut world = strip_of(3, 1);
    open(&mut world, 9);
    float_on_map(&mut world, 9);
    world.handle_action(Action::ToggleFloatingFocus);
    world.handle_action(Action::FocusWindowId(WindowId(2)));
    // By id, while the strip has focus: it goes in right of 2, unfocused.
    world.handle_action(Action::SetFloating {
        id: WindowId(9),
        floating: false,
    });
    let order: Vec<u64> = strip(&world).iter().map(|(id, _, _)| id.0).collect();
    assert_eq!(order, vec![1, 2, 9, 3]);
    assert_eq!(focused(&world), Some(2));
    // A window that floated as it opened never had a width: the default.
    assert_eq!(placement(&world, 9).rect.w, placement(&world, 1).rect.w);
}

#[test]
fn floating_by_id_does_not_steal_focus() {
    let mut world = strip_of(3, 1);
    world.handle_action(Action::SetFloating {
        id: WindowId(3),
        floating: true,
    });
    assert_eq!(focused(&world), Some(1));
    assert_eq!(floating_stack(&world), vec![3]);
    // With a floating window focused, the next one goes under it.
    world.handle_action(Action::FocusWindowId(WindowId(3)));
    world.handle_action(Action::SetFloating {
        id: WindowId(2),
        floating: true,
    });
    assert_eq!(focused(&world), Some(3));
    assert_eq!(floating_stack(&world), vec![2, 3]);
}

#[test]
fn the_asked_for_state_or_an_unknown_id_changes_nothing() {
    let mut world = strip_of(2, 1);
    open(&mut world, 9);
    float_on_map(&mut world, 9);
    let before = world.arrange();
    float_on_map(&mut world, 9);
    world.handle_action(Action::SetFloating {
        id: WindowId(9),
        floating: true,
    });
    world.handle_action(Action::SetFloating {
        id: WindowId(1),
        floating: false,
    });
    world.handle_action(Action::SetFloating {
        id: WindowId(u64::MAX),
        floating: true,
    });
    world.handle_event(Event::FloatingRequested {
        id: WindowId(404),
        floating: true,
        size: Some(Size::new(10, 10)),
    });
    assert_eq!(world.arrange(), before);
    assert!(!world.is_floating(WindowId(404)));
    // A repeat on a floating fullscreen window keeps it fullscreen.
    world.handle_action(Action::ToggleFullscreen);
    assert!(world.is_fullscreen(WindowId(9)));
    let before = world.arrange();
    world.handle_action(Action::SetFloating {
        id: WindowId(9),
        floating: true,
    });
    assert!(world.is_fullscreen(WindowId(9)));
    assert_eq!(world.arrange(), before);
}

#[test]
fn floating_frames_never_teach_the_strip_a_minimum() {
    let mut world = strip_of(2, 1);
    world.handle_action(Action::ToggleFloating);
    world.handle_event(Event::FrameObserved {
        id: WindowId(1),
        requested: Size::new(100, 100),
        actual: Size::new(900, 500),
    });
    world.handle_action(Action::ToggleFloating);
    assert_eq!(
        placement(&world, 1).rect.w,
        placement(&world, 2).rect.w,
        "the column came back wider"
    );
}

#[test]
fn moving_a_floating_window_to_another_workspace_keeps_it_floating() {
    let mut world = strip_of(2, 1);
    open(&mut world, 9);
    float_on_map(&mut world, 9);
    draw(&mut world, 9, 300, 200);
    let rect = placement(&world, 9).rect;
    let before = strip(&world);
    world.handle_action(Action::MoveWindowToWorkspace(Vertical::Down));
    assert!(world.is_floating(WindowId(9)));
    assert_eq!(focused(&world), Some(9));
    assert_eq!(placement(&world, 9).rect, rect, "same output, same place");
    let left: Vec<_> = before.iter().map(|(id, r, _)| (*id, *r)).collect();
    let now: Vec<_> = strip(&world).iter().map(|(id, r, _)| (*id, *r)).collect();
    assert_eq!(now, left);
    world.handle_action(Action::MoveWindowToWorkspaceIndex(0));
    assert_eq!(floating_stack(&world), vec![9]);
}

#[test]
fn moving_a_floating_window_to_another_output_re_centres_it_there() {
    let mut world = strip_of(1, 1);
    world.handle_event(Event::OutputAdded {
        id: OutputId(2),
        area: Rect::new(1000, 0, 1600, 900),
    });
    open_with(&mut world, 9, with_parent(1));
    float_on_map(&mut world, 9);
    draw(&mut world, 9, 200, 100);
    world.handle_action(Action::MoveFocusedWindowToOutput(OutputId(2)));
    let placed = placement(&world, 9);
    assert_eq!(placed.output, OutputId(2));
    assert!(placed.floating && placed.visible);
    assert_eq!(placed.rect, Rect::new(1700, 400, 200, 100));
    assert_eq!(focused(&world), Some(9));
}

#[test]
fn an_unplugged_output_s_floating_windows_survive() {
    let mut world = world();
    world.handle_event(Event::OutputAdded {
        id: OutputId(2),
        area: Rect::new(1000, 0, 800, 600),
    });
    world.handle_action(Action::FocusOutput(OutputId(2)));
    open(&mut world, 9);
    float_on_map(&mut world, 9);
    draw(&mut world, 9, 100, 100);
    world.handle_event(Event::OutputRemoved { id: OutputId(2) });
    assert!(world.is_floating(WindowId(9)));
    assert_eq!(placement(&world, 9).output, OutputId(1));
    // With no output left at all, it waits -- still floating -- and comes
    // back floating.
    world.handle_event(Event::OutputRemoved { id: OutputId(1) });
    assert!(world.arrange().placements.is_empty());
    world.handle_event(Event::OutputAdded {
        id: OutputId(3),
        area: SCREEN,
    });
    let placed = placement(&world, 9);
    assert!(placed.floating && placed.visible, "{placed:?}");
}

#[test]
fn a_window_floated_before_any_output_exists_arrives_floating() {
    let mut world = World::new(config());
    open(&mut world, 9);
    float_on_map(&mut world, 9);
    assert!(world.is_floating(WindowId(9)));
    world.handle_event(Event::OutputAdded {
        id: OutputId(1),
        area: SCREEN,
    });
    assert!(placement(&world, 9).floating);
}

#[test]
fn a_floating_window_goes_fullscreen_and_comes_back() {
    let mut world = strip_of(2, 1);
    open(&mut world, 9);
    float_on_map(&mut world, 9);
    draw(&mut world, 9, 300, 200);
    let floated = placement(&world, 9);
    let strip_before = strip(&world);
    world.handle_action(Action::ToggleFullscreen);
    assert_eq!(world.fullscreen_on(OutputId(1)), Some(WindowId(9)));
    let placed = placement(&world, 9);
    assert!(placed.fullscreen && placed.visible && placed.floating);
    assert_eq!(placed.rect, SCREEN);
    assert!(
        strip(&world).iter().all(|(_, _, visible)| !visible),
        "the strip shows under a covering floating window"
    );
    world.handle_action(Action::ToggleFloatingFocus);
    assert_eq!(world.fullscreen_on(OutputId(1)), None);
    assert!(!placement(&world, 9).visible);
    assert_eq!(strip(&world), strip_before);
    world.handle_action(Action::ToggleFloatingFocus);
    // It draws at the output's size while fullscreen, and leaves back where
    // it floated once it draws its own size again.
    draw(&mut world, 9, 1000, 600);
    world.handle_action(Action::ToggleFullscreen);
    assert!(world.is_floating(WindowId(9)));
    assert_eq!(placement(&world, 9).requested, None, "no clamp was learned");
    draw(&mut world, 9, 300, 200);
    assert_eq!(placement(&world, 9), floated);
    assert_eq!(strip(&world), strip_before);
}

#[test]
fn a_dialog_over_a_covering_fullscreen_window_shows_while_it_has_focus() {
    let mut world = strip_of(2, 1);
    world.handle_action(Action::ToggleFullscreen);
    assert_eq!(world.fullscreen_on(OutputId(1)), Some(WindowId(1)));
    open_with(&mut world, 9, with_parent(1));
    float_on_map(&mut world, 9);
    draw(&mut world, 9, 300, 200);
    assert_eq!(focused(&world), Some(9));
    assert!(placement(&world, 9).visible);
    assert_eq!(world.fullscreen_on(OutputId(1)), None);
    let video = placement(&world, 1);
    assert!(video.visible && video.fullscreen);
    assert_eq!(video.rect, SCREEN);
    // Its own dialog stays up above it once it covers again: a modal dialog
    // hidden under its app looks like a hang.
    world.handle_action(Action::ToggleFloatingFocus);
    assert_eq!(world.fullscreen_on(OutputId(1)), Some(WindowId(1)));
    assert!(placement(&world, 9).visible);
    let order: Vec<u64> = world
        .arrange()
        .placements
        .iter()
        .filter(|p| p.visible)
        .map(|p| p.id.0)
        .collect();
    assert_eq!(order, vec![1, 9], "the dialog is above its parent");
    // Another floating window, not the fullscreen window's, still hides.
    open(&mut world, 8);
    float_on_map(&mut world, 8);
    draw(&mut world, 8, 100, 100);
    world.handle_action(Action::FocusWindowId(WindowId(1)));
    assert!(!placement(&world, 8).visible);
    assert!(placement(&world, 9).visible);
    world.handle_event(Event::WindowClosed { id: WindowId(8) });
    world.handle_action(Action::ToggleFloatingFocus);
    world.handle_event(Event::WindowClosed { id: WindowId(9) });
    assert_eq!(focused(&world), Some(1));
    assert_eq!(world.fullscreen_on(OutputId(1)), Some(WindowId(1)));
}

/// A dialog that descends from a covering floating window through a tiled
/// one is drawn above it (fuzz seed 17: it showed but stacked below -- a
/// modal hidden under the fullscreen parent it blocks looks like a hang).
#[test]
fn a_dialog_through_a_tiled_window_draws_above_its_covering_parent() {
    let mut world = world();
    open(&mut world, 1);
    float_on_map(&mut world, 1);
    draw(&mut world, 1, 200, 200);
    // A second window kept tiled, transient for the app (auto-float off, or
    // unfloated: the parent link stays).
    open_with(&mut world, 2, with_parent(1));
    draw(&mut world, 2, 200, 200);
    open_with(&mut world, 3, with_parent(2));
    float_on_map(&mut world, 3);
    draw(&mut world, 3, 200, 200);
    world.handle_event(Event::FocusObserved { id: WindowId(1) });
    world.handle_event(Event::FullscreenRequested {
        id: WindowId(1),
        fullscreen: true,
    });
    assert_eq!(world.fullscreen_on(OutputId(1)), Some(WindowId(1)));
    assert!(placement(&world, 3).visible, "the dialog stays up");
    let order: Vec<u64> = world
        .arrange()
        .placements
        .iter()
        .filter(|p| p.visible)
        .map(|p| p.id.0)
        .collect();
    assert_eq!(order, vec![1, 3], "the dialog is above its parent");
}

/// The same lift when the transient links close a loop: a hostile client can
/// name any parent, including a cycle through a tiled window back to the
/// covering window itself. The dialog still draws above the covering window
/// it descends from (found by the randomized invariant test, which asserts
/// "every window above its parent" and had no exemption for this shape).
#[test]
fn a_dialog_on_a_parent_cycle_still_draws_above_its_covering_parent() {
    let mut world = world();
    // The app, tiled and transient for a window that does not exist yet.
    open_with(&mut world, 1, with_parent(3));
    draw(&mut world, 1, 200, 200);
    open_with(&mut world, 2, with_parent(1));
    float_on_map(&mut world, 2);
    draw(&mut world, 2, 200, 200);
    // The second dialog is transient for the first, closing the loop back to
    // the app.
    open_with(&mut world, 3, with_parent(2));
    float_on_map(&mut world, 3);
    draw(&mut world, 3, 200, 200);
    world.handle_event(Event::FocusObserved { id: WindowId(3) });
    world.handle_event(Event::FullscreenRequested {
        id: WindowId(3),
        fullscreen: true,
    });
    assert_eq!(world.fullscreen_on(OutputId(1)), Some(WindowId(3)));
    assert!(placement(&world, 2).visible, "the dialog stays up");
    let order: Vec<u64> = world
        .arrange()
        .placements
        .iter()
        .filter(|p| p.visible)
        .map(|p| p.id.0)
        .collect();
    assert_eq!(order, vec![3, 2], "the dialog is above its parent");
}

#[test]
fn floating_or_un_floating_a_fullscreen_window_ends_its_fullscreen() {
    let mut world = strip_of(2, 1);
    world.handle_action(Action::ToggleFullscreen);
    world.handle_action(Action::ToggleFloating);
    assert!(world.is_floating(WindowId(1)));
    assert!(!world.is_fullscreen(WindowId(1)));
    world.handle_action(Action::ToggleFullscreen);
    world.handle_action(Action::ToggleFloating);
    assert!(!world.is_floating(WindowId(1)));
    assert!(!world.is_fullscreen(WindowId(1)));
}

#[test]
fn closing_a_focused_floating_window_hands_focus_back() {
    let mut world = strip_of(3, 3);
    open_with(&mut world, 9, with_parent(1));
    float_on_map(&mut world, 9);
    world.handle_event(Event::WindowClosed { id: WindowId(9) });
    assert_eq!(focused(&world), Some(1));
    // To a floating parent, raising it over another floating window.
    let mut world = strip_of(1, 1);
    open(&mut world, 7);
    float_on_map(&mut world, 7);
    open(&mut world, 8);
    float_on_map(&mut world, 8);
    open_with(&mut world, 9, with_parent(7));
    float_on_map(&mut world, 9);
    world.handle_event(Event::WindowClosed { id: WindowId(9) });
    assert_eq!(focused(&world), Some(7));
    assert_eq!(floating_stack(&world), vec![8, 7]);
    // No parent: the next floating window, then the strip.
    world.handle_event(Event::WindowClosed { id: WindowId(7) });
    assert_eq!(focused(&world), Some(8));
    world.handle_event(Event::WindowClosed { id: WindowId(8) });
    assert_eq!(focused(&world), Some(1));
    // A floating window that was not focused closing moves no focus, not
    // even to its parent: the user is typing in the strip.
    let mut world = strip_of(2, 2);
    open_with(&mut world, 9, with_parent(1));
    float_on_map(&mut world, 9);
    world.handle_action(Action::ToggleFloatingFocus);
    world.handle_event(Event::WindowClosed { id: WindowId(9) });
    assert_eq!(focused(&world), Some(2));
}

#[test]
fn a_new_window_opening_takes_focus_to_the_strip() {
    let mut world = strip_of(1, 1);
    open(&mut world, 9);
    float_on_map(&mut world, 9);
    draw(&mut world, 9, 100, 100);
    open(&mut world, 2);
    assert_eq!(focused(&world), Some(2));
    assert!(placement(&world, 9).visible, "the floating window stays up");
}

/// A dialog whose parent is stacked under a fullscreen sibling in its
/// column: closing it must not hand focus to the parent (which would leave
/// the sibling fullscreen without being its column's focused window) --
/// nor end a fullscreen the dialog had nothing to do with.
#[test]
fn closing_a_dialog_does_not_refocus_a_parent_behind_a_fullscreen_sibling() {
    let mut world = strip_of(1, 1);
    open(&mut world, 2);
    world.handle_action(Action::ConsumeOrExpel(Horizontal::Left));
    world.handle_action(Action::FocusWindow(Vertical::Up));
    assert_eq!(focused(&world), Some(1));
    world.handle_action(Action::ToggleFullscreen);
    assert!(world.is_fullscreen(WindowId(1)));
    open_with(&mut world, 9, with_parent(2));
    float_on_map(&mut world, 9);
    world.handle_event(Event::WindowClosed { id: WindowId(9) });
    assert!(
        world.is_fullscreen(WindowId(1)),
        "an unrelated fullscreen ended"
    );
    assert_eq!(focused(&world), Some(1));
    assert_eq!(world.fullscreen_on(OutputId(1)), Some(WindowId(1)));
}

/// A dialog alone on an inactive workspace, whose parent is on the next
/// one: closing it drops its workspace, and nothing may refocus the
/// neighbour that slid into its index.
#[test]
fn closing_a_lone_dialog_on_an_inactive_workspace_moves_no_other_focus() {
    let mut world = world();
    open(&mut world, 9);
    float_on_map(&mut world, 9);
    world.handle_action(Action::FocusWorkspace(Vertical::Down));
    open(&mut world, 1);
    open(&mut world, 2);
    world.handle_action(Action::FocusWindowId(WindowId(2)));
    // Give the dialog a parent on the second workspace after the fact.
    world.handle_event(Event::WindowChanged {
        id: WindowId(9),
        info: with_parent(1),
    });
    world.handle_event(Event::WindowClosed { id: WindowId(9) });
    assert_eq!(focused(&world), Some(2));
}

/// The review's repro: the strip empties while a floating window has focus
/// by default; un-floating a *different* floating window by id must not
/// take focus with it (`set-floating` never moves focus), and neither may a
/// window opening without focus.
#[test]
fn un_floating_into_an_empty_strip_leaves_focus_where_it_was() {
    let mut world = world();
    open(&mut world, 1);
    draw(&mut world, 1, 485, 580);
    for id in [2, 3] {
        open(&mut world, id);
        float_on_map(&mut world, id);
        draw(&mut world, id, 100, 100);
    }
    world.handle_action(Action::FocusWindowId(WindowId(1)));
    world.handle_event(Event::WindowClosed { id: WindowId(1) });
    assert_eq!(focused(&world), Some(3));
    world.handle_action(Action::SetFloating {
        id: WindowId(2),
        floating: false,
    });
    assert_eq!(focused(&world), Some(3));
    assert!(!world.is_floating(WindowId(2)));
    world.handle_event(Event::WindowOpened {
        id: WindowId(4),
        info: WindowInfo::default(),
        output: None,
        focus: false,
    });
    assert_eq!(focused(&world), Some(3));
    // The strip still works: the toggle reaches the un-floated column.
    world.handle_action(Action::ToggleFloatingFocus);
    assert!(matches!(focused(&world), Some(2) | Some(4)));
}

/// A floating fullscreen window (a fixed-size game floated as it opened)
/// that opens a dialog: it stays up behind the dialog, full size, as a
/// fullscreen column does -- the strip does not show through -- and a
/// click back on it keeps the dialog up above it.
#[test]
fn a_floating_fullscreen_parent_stays_up_behind_its_dialog() {
    let mut world = strip_of(2, 1);
    open(&mut world, 7);
    float_on_map(&mut world, 7);
    draw(&mut world, 7, 300, 200);
    world.handle_action(Action::ToggleFullscreen);
    assert_eq!(world.fullscreen_on(OutputId(1)), Some(WindowId(7)));
    open_with(&mut world, 9, with_parent(7));
    float_on_map(&mut world, 9);
    draw(&mut world, 9, 200, 100);
    assert_eq!(focused(&world), Some(9));
    let game = placement(&world, 7);
    assert!(game.visible && game.fullscreen, "{game:?}");
    assert_eq!(game.rect, SCREEN);
    assert!(placement(&world, 9).visible);
    assert!(
        strip(&world).iter().all(|(_, _, visible)| !visible),
        "the strip shows through a fullscreen window"
    );
    let order: Vec<u64> = world
        .arrange()
        .placements
        .iter()
        .filter(|p| p.visible)
        .map(|p| p.id.0)
        .collect();
    assert_eq!(order, vec![7, 9]);
    // Nothing covers while the dialog has focus (the same rule as for a
    // fullscreen column under a focused dialog).
    assert_eq!(world.fullscreen_on(OutputId(1)), None);
    world.handle_event(Event::FocusObserved { id: WindowId(7) });
    assert_eq!(world.fullscreen_on(OutputId(1)), Some(WindowId(7)));
    let order: Vec<u64> = world
        .arrange()
        .placements
        .iter()
        .filter(|p| p.visible)
        .map(|p| p.id.0)
        .collect();
    assert_eq!(order, vec![7, 9]);
    world.handle_action(Action::ToggleFloatingFocus);
    assert!(!placement(&world, 7).visible);
    assert!(placement(&world, 9).visible);
    assert!(strip(&world).iter().any(|(_, _, visible)| *visible));
}

/// The centre of `rect`'s part inside `within`.
fn visible_centre(rect: Rect, within: Rect) -> (i32, i32) {
    let shown = rect.intersection(within);
    (shown.x + shown.w / 2, shown.y + shown.h / 2)
}

fn rect_centre(rect: Rect) -> (i32, i32) {
    (rect.x + rect.w / 2, rect.y + rect.h / 2)
}

/// A dialog centred on its parent, then the output shrinks (a scale change,
/// a nested window resized): re-centred on the parent where it now is, not
/// left at a centre measured against the old size (on 4K -> 1080p that
/// clamped it into a corner).
#[test]
fn a_dialog_is_re_centred_when_its_output_changes_size() {
    let mut world = World::new(config());
    let big = Rect::new(0, 0, 3840, 2160);
    world.handle_event(Event::OutputAdded {
        id: OutputId(1),
        area: big,
    });
    for id in 1..=3 {
        open(&mut world, id);
        draw(&mut world, id, 1000, 1000);
    }
    world.handle_action(Action::FocusWindowId(WindowId(3)));
    open_with(&mut world, 9, with_parent(3));
    float_on_map(&mut world, 9);
    draw(&mut world, 9, 200, 100);
    assert_eq!(
        rect_centre(placement(&world, 9).rect),
        visible_centre(placement(&world, 3).rect, big)
    );
    let small = Rect::new(0, 0, 1920, 1080);
    world.handle_event(Event::OutputChanged {
        id: OutputId(1),
        area: small,
    });
    let parent = placement(&world, 3);
    assert!(parent.visible, "{parent:?}");
    assert_eq!(
        rect_centre(placement(&world, 9).rect),
        visible_centre(parent.rect, small)
    );
    // The same area again moves nothing.
    let before = world.arrange();
    world.handle_event(Event::OutputChanged {
        id: OutputId(1),
        area: small,
    });
    assert_eq!(world.arrange(), before);
}

/// Unplugged: a dialog and its parent adopted by the remaining output are
/// re-centred there on the parent -- on the adopted workspace, which is not
/// the active one, as the parent would be placed -- and show so once that
/// workspace is switched to.
#[test]
fn a_dialog_adopted_from_an_unplugged_output_is_re_centred() {
    let mut world = world();
    world.handle_event(Event::OutputAdded {
        id: OutputId(2),
        area: Rect::new(1000, 0, 3840, 2160),
    });
    world.handle_action(Action::FocusOutput(OutputId(2)));
    for id in 1..=2 {
        open(&mut world, id);
        draw(&mut world, id, 1000, 1000);
    }
    open_with(&mut world, 9, with_parent(2));
    float_on_map(&mut world, 9);
    draw(&mut world, 9, 200, 100);
    world.handle_event(Event::OutputRemoved { id: OutputId(2) });
    world.handle_action(Action::FocusWindowId(WindowId(9)));
    let dialog = placement(&world, 9);
    assert_eq!(dialog.output, OutputId(1));
    assert!(dialog.visible, "{dialog:?}");
    let usable = world.usable_area(OutputId(1)).expect("output 1");
    let parent = placement(&world, 2);
    assert_eq!(
        rect_centre(dialog.rect),
        visible_centre(parent.rect, usable)
    );
}

/// Every output gone: the dialog and its parent wait unplaced, and on the
/// next output -- of another size -- the dialog is centred on its parent
/// again, not wherever the old output's centre lands.
#[test]
fn a_dialog_that_waited_for_an_output_is_centred_on_its_parent_there() {
    let mut world = World::new(config());
    world.handle_event(Event::OutputAdded {
        id: OutputId(1),
        area: Rect::new(0, 0, 3840, 2160),
    });
    for id in 1..=3 {
        open(&mut world, id);
        draw(&mut world, id, 1000, 1000);
    }
    // The first column: in view on the next output too, where the windows
    // are placed from the left again. (A parent out of view there centres
    // the dialog on the output instead, like any parent out of view.)
    world.handle_action(Action::FocusWindowId(WindowId(1)));
    open_with(&mut world, 9, with_parent(1));
    float_on_map(&mut world, 9);
    draw(&mut world, 9, 200, 100);
    world.handle_event(Event::OutputRemoved { id: OutputId(1) });
    assert!(world.is_floating(WindowId(9)));
    world.handle_event(Event::OutputAdded {
        id: OutputId(2),
        area: SCREEN,
    });
    world.handle_action(Action::FocusWindowId(WindowId(9)));
    let dialog = placement(&world, 9);
    assert!(dialog.visible && dialog.floating, "{dialog:?}");
    let parent = placement(&world, 1);
    assert!(parent.visible, "{parent:?}");
    let usable = world.usable_area(OutputId(2)).expect("output 2");
    assert_eq!(
        rect_centre(dialog.rect),
        visible_centre(parent.rect, usable)
    );
}

/// The single-window query (`window_rect`, what `parent_centre` centres on)
/// agrees with the arrangement for every window, on every shape it matters
/// on: stacked columns, a covering and a non-covering fullscreen column, a
/// scrolled strip, floating windows (a dialog chain and a fullscreen one),
/// an inactive workspace, and a second output. This is what keeps the query
/// from drifting from `place_strip` / `place_floating_window`.
#[test]
fn every_single_window_query_matches_the_arrangement() {
    let mut world = world();
    for id in 1..=8 {
        open(&mut world, id);
        draw(&mut world, id, 485, 580);
        if id % 3 == 0 {
            world.handle_action(Action::ConsumeOrExpel(Horizontal::Left));
        }
    }
    // Fullscreen on the focused column (covering) and, after moving focus
    // away, on a column that no longer covers.
    world.handle_action(Action::FocusWindowId(WindowId(2)));
    world.handle_action(Action::ToggleFullscreen);
    world.handle_action(Action::FocusWindowId(WindowId(8)));
    world.handle_action(Action::ToggleFullscreen);
    open_with(&mut world, 9, with_parent(3));
    float_on_map(&mut world, 9);
    draw(&mut world, 9, 200, 100);
    open_with(&mut world, 10, with_parent(9));
    float_on_map(&mut world, 10);
    draw(&mut world, 10, 200, 100);
    world.handle_event(Event::FullscreenRequested {
        id: WindowId(10),
        fullscreen: true,
    });
    world.handle_action(Action::FocusWorkspace(Vertical::Down));
    for id in 11..=13 {
        open(&mut world, id);
        draw(&mut world, id, 485, 580);
    }
    world.handle_action(Action::ToggleFullscreen);
    world.handle_event(Event::OutputAdded {
        id: OutputId(2),
        area: Rect::new(1000, 0, 800, 600),
    });
    world.handle_action(Action::FocusOutput(OutputId(2)));
    for id in 14..=15 {
        open(&mut world, id);
        draw(&mut world, id, 300, 200);
    }
    open_with(&mut world, 16, with_parent(14));
    float_on_map(&mut world, 16);
    draw(&mut world, 16, 200, 100);

    let arrangement = world.arrange();
    assert!(arrangement.placements.len() >= 16, "all windows placed");
    for placement in &arrangement.placements {
        let loc = world.locate(placement.id).expect("placed, so located");
        assert_eq!(
            world.window_rect(placement.id, loc),
            Some(placement.rect),
            "query disagrees for {:?}",
            placement.id
        );
    }
}

/// A dialog whose parent is stacked behind a sibling that is neither
/// fullscreen nor maximized: nothing covers the parent, so closing the
/// dialog hands focus back to it like any other.
#[test]
fn closing_a_dialog_refocuses_a_stacked_parent_nothing_covers() {
    let mut world = strip_of(1, 1);
    open(&mut world, 2);
    world.handle_action(Action::ConsumeOrExpel(Horizontal::Left));
    assert_eq!(focused(&world), Some(2), "the parent's sibling is focused");
    open_with(&mut world, 9, with_parent(1));
    float_on_map(&mut world, 9);
    assert_eq!(focused(&world), Some(9));
    world.handle_event(Event::WindowClosed { id: WindowId(9) });
    assert_eq!(focused(&world), Some(1));
}

/// A floating fullscreen window stays up, full size, under an unrelated
/// floating window focused above it: the focused window shows, and what is
/// stacked below the fullscreen one hides. No parent links, so the stack
/// order is the drawing order.
#[test]
fn an_unrelated_floating_window_focused_above_a_floating_fullscreen_one_shows() {
    let mut world = strip_of(1, 1);
    for id in [8, 7] {
        open(&mut world, id);
        float_on_map(&mut world, id);
        draw(&mut world, id, 300, 200);
    }
    world.handle_action(Action::ToggleFullscreen);
    assert_eq!(world.fullscreen_on(OutputId(1)), Some(WindowId(7)));
    open(&mut world, 9);
    float_on_map(&mut world, 9);
    draw(&mut world, 9, 200, 100);
    assert_eq!(floating_stack(&world), vec![8, 7, 9]);
    assert_eq!(focused(&world), Some(9));
    assert!(placement(&world, 9).visible, "the focused window is hidden");
    let game = placement(&world, 7);
    assert!(game.visible && game.fullscreen, "{game:?}");
    assert!(!placement(&world, 8).visible, "a window below it shows");
    assert!(!placement(&world, 1).visible, "the strip shows through");
}

/// The maximized twin: an unrelated floating window focused above a
/// floating maximized one shows, so input never goes to a window the user
/// cannot see, and only what is drawn below the maximized window hides.
#[test]
fn an_unrelated_floating_window_focused_above_a_floating_maximized_one_shows() {
    let mut world = strip_of(1, 1);
    for id in [8, 7] {
        open(&mut world, id);
        float_on_map(&mut world, id);
        draw(&mut world, id, 300, 200);
    }
    world.handle_action(Action::ToggleMaximize);
    assert_eq!(world.maximized_on(OutputId(1)), Some(WindowId(7)));
    open(&mut world, 9);
    float_on_map(&mut world, 9);
    draw(&mut world, 9, 200, 100);
    assert_eq!(floating_stack(&world), vec![8, 7, 9]);
    assert_eq!(focused(&world), Some(9));
    assert!(placement(&world, 9).visible, "the focused window is hidden");
    let maxed = placement(&world, 7);
    assert!(maxed.visible && maxed.maximized, "{maxed:?}");
    assert_eq!(maxed.rect, Rect::new(10, 10, 980, 580), "the usable area");
    assert!(!placement(&world, 8).visible, "a window below it shows");
    assert!(!placement(&world, 1).visible, "the strip shows through");
}

/// With a floating fullscreen and a floating maximized window under the
/// focused one, only the topmost of the two shows: everything drawn below
/// it hides, the other one included, and everything above it shows.
#[test]
fn only_the_topmost_of_a_floating_fullscreen_and_maximized_pair_shows() {
    for (bottom, top) in [(6, 7), (7, 6)] {
        let mut world = strip_of(1, 1);
        for id in [bottom, 5, top] {
            open(&mut world, id);
            float_on_map(&mut world, id);
            draw(&mut world, id, 300, 200);
        }
        world.handle_event(Event::FullscreenRequested {
            id: WindowId(6),
            fullscreen: true,
        });
        world.handle_event(Event::MaximizeRequested {
            id: WindowId(7),
            maximized: true,
        });
        open(&mut world, 9);
        float_on_map(&mut world, 9);
        draw(&mut world, 9, 200, 100);
        assert_eq!(floating_stack(&world), vec![bottom, 5, top, 9]);
        assert_eq!(focused(&world), Some(9));
        assert!(placement(&world, 9).visible, "the focused window is hidden");
        assert!(placement(&world, top).visible, "{top} is hidden");
        for below in [bottom, 5, 1] {
            assert!(
                !placement(&world, below).visible,
                "{below} shows under {top}"
            );
        }
    }
}

/// A focused floating maximized window hides a floating fullscreen one
/// stacked below it, and everything between them.
#[test]
fn a_focused_floating_maximized_window_hides_a_floating_fullscreen_one_below_it() {
    let mut world = strip_of(1, 1);
    for id in [6, 5, 7] {
        open(&mut world, id);
        float_on_map(&mut world, id);
        draw(&mut world, id, 300, 200);
    }
    world.handle_event(Event::FullscreenRequested {
        id: WindowId(6),
        fullscreen: true,
    });
    world.handle_event(Event::MaximizeRequested {
        id: WindowId(7),
        maximized: true,
    });
    assert_eq!(floating_stack(&world), vec![6, 5, 7]);
    assert_eq!(focused(&world), Some(7));
    let maxed = placement(&world, 7);
    assert!(maxed.visible && maxed.maximized, "{maxed:?}");
    for below in [6, 5, 1] {
        assert!(!placement(&world, below).visible, "{below} shows under 7");
    }
}

/// A fullscreen or maximized dialog is drawn above its parent, and still
/// shows while the parent has focus: it covers the parent rather than
/// hide, since a modal dialog hidden under the app it blocks looks like a
/// hang.
#[test]
fn a_fullscreen_or_maximized_dialog_covers_its_focused_parent() {
    for fullscreen in [true, false] {
        let mut world = strip_of(1, 1);
        open(&mut world, 7);
        float_on_map(&mut world, 7);
        draw(&mut world, 7, 300, 200);
        open_with(&mut world, 8, with_parent(7));
        float_on_map(&mut world, 8);
        draw(&mut world, 8, 200, 100);
        if fullscreen {
            world.handle_event(Event::FullscreenRequested {
                id: WindowId(8),
                fullscreen: true,
            });
        } else {
            world.handle_event(Event::MaximizeRequested {
                id: WindowId(8),
                maximized: true,
            });
        }
        world.handle_action(Action::FocusWindowId(WindowId(7)));
        assert_eq!(floating_stack(&world), vec![8, 7]);
        assert_eq!(focused(&world), Some(7));
        assert!(placement(&world, 8).visible, "the dialog is hidden");
        assert!(
            !placement(&world, 7).visible,
            "the parent shows over its dialog"
        );
        assert!(!placement(&world, 1).visible, "the strip shows through");
    }
}

/// A floating maximized app clicked above its own fullscreen or maximized
/// dialog, then an unrelated window focused: the app shows under the focus,
/// and so does the dialog drawn above it.
#[test]
fn a_dialog_drawn_above_the_shown_maximized_window_shows() {
    for fullscreen in [true, false] {
        let mut world = strip_of(1, 1);
        open(&mut world, 7);
        float_on_map(&mut world, 7);
        draw(&mut world, 7, 300, 200);
        world.handle_event(Event::MaximizeRequested {
            id: WindowId(7),
            maximized: true,
        });
        open_with(&mut world, 8, with_parent(7));
        float_on_map(&mut world, 8);
        draw(&mut world, 8, 200, 100);
        if fullscreen {
            world.handle_event(Event::FullscreenRequested {
                id: WindowId(8),
                fullscreen: true,
            });
        } else {
            world.handle_event(Event::MaximizeRequested {
                id: WindowId(8),
                maximized: true,
            });
        }
        world.handle_action(Action::FocusWindowId(WindowId(7)));
        open(&mut world, 9);
        float_on_map(&mut world, 9);
        draw(&mut world, 9, 200, 100);
        assert_eq!(floating_stack(&world), vec![8, 7, 9]);
        assert_eq!(focused(&world), Some(9));
        for id in [7, 8, 9] {
            assert!(placement(&world, id).visible, "{id} is hidden");
        }
        assert!(!placement(&world, 1).visible, "the strip shows through");
    }
}

/// A maximized dialog of a plain floating window stacked above the shown
/// maximized one is drawn above both, and shows: only what is drawn below
/// the shown window hides.
#[test]
fn a_dialog_of_a_window_above_the_shown_maximized_one_shows() {
    let mut world = strip_of(1, 1);
    open(&mut world, 6);
    float_on_map(&mut world, 6);
    draw(&mut world, 6, 300, 200);
    open_with(&mut world, 8, with_parent(6));
    float_on_map(&mut world, 8);
    draw(&mut world, 8, 200, 100);
    open(&mut world, 7);
    float_on_map(&mut world, 7);
    draw(&mut world, 7, 300, 200);
    for id in [7, 8] {
        world.handle_event(Event::MaximizeRequested {
            id: WindowId(id),
            maximized: true,
        });
    }
    for id in [8, 7, 6] {
        world.handle_action(Action::FocusWindowId(WindowId(id)));
    }
    open(&mut world, 9);
    float_on_map(&mut world, 9);
    draw(&mut world, 9, 200, 100);
    assert_eq!(floating_stack(&world), vec![8, 7, 6, 9]);
    assert_eq!(focused(&world), Some(9));
    for id in [7, 6, 8, 9] {
        assert!(placement(&world, id).visible, "{id} is hidden");
    }
    assert!(!placement(&world, 1).visible, "the strip shows through");
}

/// A focused covering parent with a floating dialog of its own: the parent
/// is window 7 floating or window 1 tiled, fullscreen or maximized as asked,
/// and the dialog 8 fullscreen or maximized. Focus ends on the parent.
fn covering_parent_with_dialog(
    floating_parent: bool,
    parent_fullscreen: bool,
    dialog_fullscreen: bool,
) -> (World, u64) {
    let mut world = strip_of(1, 1);
    let parent = if floating_parent { 7 } else { 1 };
    if floating_parent {
        open(&mut world, 7);
        float_on_map(&mut world, 7);
        draw(&mut world, 7, 300, 200);
    }
    if parent_fullscreen {
        world.handle_event(Event::FullscreenRequested {
            id: WindowId(parent),
            fullscreen: true,
        });
    } else {
        world.handle_event(Event::MaximizeRequested {
            id: WindowId(parent),
            maximized: true,
        });
    }
    open_with(&mut world, 8, with_parent(parent));
    float_on_map(&mut world, 8);
    draw(&mut world, 8, 200, 100);
    if dialog_fullscreen {
        world.handle_event(Event::FullscreenRequested {
            id: WindowId(8),
            fullscreen: true,
        });
    } else {
        world.handle_event(Event::MaximizeRequested {
            id: WindowId(8),
            maximized: true,
        });
    }
    world.handle_action(Action::FocusWindowId(WindowId(parent)));
    assert_eq!(focused(&world), Some(parent));
    (world, parent)
}

/// The dialog-above-parent rule while the parent covers: the dialog shows
/// instead of waiting for focus (a modal dialog hidden under the app it
/// blocks looks like a hang). A fullscreen one covers its parent, which
/// hides; a maximized one leaves it drawn underneath.
fn assert_the_dialog_covers(floating_parent: bool, parent_fullscreen: bool) {
    for dialog_fullscreen in [true, false] {
        let (world, parent) =
            covering_parent_with_dialog(floating_parent, parent_fullscreen, dialog_fullscreen);
        let case = format!("dialog fullscreen={dialog_fullscreen}");
        let dialog = placement(&world, 8);
        assert!(dialog.visible, "{case}: the dialog waits for focus");
        assert_eq!(dialog.fullscreen, dialog_fullscreen, "{case}");
        assert_eq!(
            placement(&world, parent).visible,
            !dialog_fullscreen,
            "{case}: a fullscreen dialog covers its parent, a maximized one does not"
        );
    }
}

#[test]
fn a_fullscreen_or_maximized_dialog_covers_its_focused_floating_fullscreen_parent() {
    assert_the_dialog_covers(true, true);
}

#[test]
fn a_fullscreen_or_maximized_dialog_covers_its_focused_floating_maximized_parent() {
    assert_the_dialog_covers(true, false);
}

#[test]
fn a_fullscreen_or_maximized_dialog_covers_its_focused_tiled_fullscreen_parent() {
    assert_the_dialog_covers(false, true);
}

/// The same rule while the strip has focus: clicking a plain or maximized
/// tiled window under its own fullscreen or maximized floating dialog keeps
/// the dialog up, covering it, rather than hiding a modal dialog under the
/// app it blocks. (An unrelated fullscreen or maximized floating window
/// still hides while the strip has focus.) Every dialog kind is checked
/// before the test fails, so a failure names each case.
fn assert_the_dialog_stays_up_over_its_tiled_parent(parent_maximized: bool) {
    let mut failures = Vec::new();
    for dialog_fullscreen in [true, false] {
        let mut world = strip_of(1, 1);
        if parent_maximized {
            world.handle_event(Event::MaximizeRequested {
                id: WindowId(1),
                maximized: true,
            });
        }
        open_with(&mut world, 8, with_parent(1));
        float_on_map(&mut world, 8);
        draw(&mut world, 8, 200, 100);
        if dialog_fullscreen {
            world.handle_event(Event::FullscreenRequested {
                id: WindowId(8),
                fullscreen: true,
            });
        } else {
            world.handle_event(Event::MaximizeRequested {
                id: WindowId(8),
                maximized: true,
            });
        }
        world.handle_action(Action::FocusWindowId(WindowId(1)));
        assert_eq!(focused(&world), Some(1));
        let dialog = placement(&world, 8);
        assert_eq!(dialog.fullscreen, dialog_fullscreen);
        let parent = placement(&world, 1);
        if !dialog.visible || parent.visible {
            failures.push(format!(
                "dialog fullscreen={dialog_fullscreen}: dialog visible={}, parent visible={}",
                dialog.visible, parent.visible
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "the dialog does not cover its parent: {failures:#?}"
    );
}

#[test]
fn a_fullscreen_or_maximized_dialog_stays_up_over_its_focused_plain_tiled_parent() {
    assert_the_dialog_stays_up_over_its_tiled_parent(false);
}

#[test]
fn a_fullscreen_or_maximized_dialog_stays_up_over_its_focused_maximized_tiled_parent() {
    assert_the_dialog_stays_up_over_its_tiled_parent(true);
}

#[test]
fn focus_window_switches_between_exactly_two_floating_windows() {
    let mut world = strip_of(1, 1);
    for id in [8, 9] {
        open(&mut world, id);
        float_on_map(&mut world, id);
    }
    assert_eq!(focused(&world), Some(9));
    world.handle_action(Action::FocusWindow(Vertical::Down));
    assert_eq!(floating_stack(&world), vec![9, 8]);
    assert_eq!(focused(&world), Some(8));
    world.handle_action(Action::FocusWindow(Vertical::Up));
    assert_eq!(floating_stack(&world), vec![8, 9]);
    assert_eq!(focused(&world), Some(9));
}

/// Under a bar, a floating window's fullscreen frame (the whole output) is
/// larger than the usable area by design: it must not be learned as a clamp
/// the window is held to after leaving fullscreen.
#[test]
fn a_floating_window_leaving_fullscreen_under_a_bar_keeps_its_own_size() {
    let mut world = world();
    world.handle_event(Event::OutputUsableAreaChanged {
        id: OutputId(1),
        area: BAR,
    });
    open(&mut world, 9);
    float_on_map(&mut world, 9);
    draw(&mut world, 9, 300, 200);
    let floated = placement(&world, 9);
    world.handle_action(Action::ToggleFullscreen);
    draw(&mut world, 9, 1000, 600);
    world.handle_action(Action::ToggleFullscreen);
    assert!(!world.is_fullscreen(WindowId(9)));
    assert_eq!(placement(&world, 9).requested, None, "a clamp was learned");
    draw(&mut world, 9, 300, 200);
    assert_eq!(placement(&world, 9), floated);
}
