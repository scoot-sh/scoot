//! Random sequences of events and actions, checking the tree's invariants after
//! every step.

use super::*;
use crate::world::floating_move::floating_rect;
use crate::{Action, Edges, EvictedOutput, Horizontal, Size, SizeHints, Vertical};

/// xorshift64*: deterministic and dependency-free.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    fn size(&mut self, max: usize) -> i32 {
        self.below(max) as i32
    }
}

fn random_info(rng: &mut Rng, windows: &[WindowId]) -> WindowInfo {
    let min = if rng.chance(30) {
        Size::new(rng.size(1200), rng.size(900))
    } else {
        Size::default()
    };
    // A maximum as a client might declare one: usually none, sometimes
    // plausible, sometimes below the minimum or i32-extreme.
    let max = match rng.below(6) {
        0 => Size::new(rng.size(1500), rng.size(1000)),
        1 => Size::new(i32::MAX, i32::MIN),
        _ => Size::default(),
    };
    // Sometimes transient for another window -- usually a live one,
    // sometimes a stale or wild id, and now and then itself.
    let parent = rng.chance(30).then(|| random_window(rng, windows));
    WindowInfo {
        hints: SizeHints { min, max },
        parent,
        ..WindowInfo::default()
    }
}

/// A size a platform might ask a floating window for: usually plausible,
/// sometimes zero, negative or i32-extreme (a window rule's numbers are the
/// user's, and a future platform's may be anyone's).
fn random_float_size(rng: &mut Rng) -> Option<Size> {
    match rng.below(6) {
        0 => None,
        1 => Some(Size::new(i32::MAX, i32::MAX)),
        2 => Some(Size::new(0, -5)),
        _ => Some(Size::new(rng.size(3000), rng.size(2000))),
    }
}

fn random_area(rng: &mut Rng) -> Rect {
    Rect::new(
        rng.size(4000),
        0,
        300 + rng.size(1700),
        200 + rng.size(1000),
    )
}

/// A usable area as a platform might report one: usually a plausible strip
/// taken off an edge, sometimes a degenerate or i32-extreme rectangle, since
/// the numbers behind it are a client's own (a layer surface's exclusive zone
/// and margins are raw `i32`s off the wire).
fn random_usable_area(rng: &mut Rng) -> Rect {
    match rng.below(10) {
        0 => Rect::new(i32::MIN, i32::MIN, i32::MAX, i32::MAX),
        1 => Rect::new(i32::MAX, i32::MAX, i32::MAX, i32::MAX),
        2 => Rect::new(0, 0, 0, 0),
        3 => Rect::new(rng.size(2000), rng.size(2000), -1, -1),
        _ => Rect::new(
            rng.size(4000),
            rng.size(1000),
            rng.size(4000),
            rng.size(1500),
        ),
    }
}

fn random_action(
    rng: &mut Rng,
    windows: &[WindowId],
    floating: &[WindowId],
    outputs: &[(OutputId, Rect)],
) -> Action {
    let areas: Vec<Rect> = outputs.iter().map(|&(_, area)| area).collect();
    let outputs: Vec<OutputId> = outputs.iter().map(|&(id, _)| id).collect();
    let outputs = outputs.as_slice();
    let horizontal = if rng.chance(50) {
        Horizontal::Left
    } else {
        Horizontal::Right
    };
    let vertical = if rng.chance(50) {
        Vertical::Up
    } else {
        Vertical::Down
    };
    // A move or resize names a floating window most of the time: that is
    // what a drag or an agent names, and anything else is ignored.
    let target = |rng: &mut Rng| {
        if !floating.is_empty() && rng.chance(80) {
            floating[rng.below(floating.len())]
        } else {
            random_window(rng, windows)
        }
    };
    match rng.below(31) {
        0 => Action::FocusColumn(horizontal),
        30 => Action::ScrollViewToColumn(match rng.below(8) {
            0 => usize::MAX,
            1 => usize::MAX / 2,
            other => other,
        }),
        1 => Action::FocusWindow(vertical),
        2 => Action::MoveColumn(horizontal),
        3 => Action::MoveWindow(vertical),
        4 => Action::ConsumeOrExpel(horizontal),
        5 => Action::CycleColumnWidth,
        6 => Action::FocusWorkspace(vertical),
        7 => Action::MoveWindowToWorkspace(vertical),
        8 if !windows.is_empty() => Action::FocusWindowId(windows[rng.below(windows.len())]),
        // Usually a plausible position, sometimes a wild one: this index
        // comes off a wire (`ext-workspace-v1`'s `activate`), so "a client
        // asked for workspace 2^63" has to be as ordinary as "workspace 1".
        9 => Action::FocusWorkspaceIndex(match rng.below(8) {
            0 => usize::MAX,
            1 => usize::MAX / 2,
            other => other,
        }),
        // The move half takes the same shape: an absolute index off the
        // same wire, wild values included, and the window must survive all
        // of them (the out-of-range case leaves it where it was).
        10 => Action::MoveWindowToWorkspaceIndex(match rng.below(8) {
            0 => usize::MAX,
            1 => usize::MAX / 2,
            other => other,
        }),
        // The cross-output halves: usually a live output, sometimes a stale
        // or wild id off the same wire -- and the window must survive all of
        // them (an unknown id leaves it where it was, and focus stays valid).
        11 => Action::MoveFocusedWindowToOutput(random_output(rng, outputs)),
        12 => Action::FocusOutput(random_output(rng, outputs)),
        // The absolute width half: usually a plausible position, sometimes a
        // wild one off the same wire -- and the column must survive all of
        // them (an out-of-range index is ignored, and the stored preset stays
        // a valid index into the width list).
        13 => Action::SetColumnWidth(match rng.below(8) {
            0 => usize::MAX,
            1 => usize::MAX / 2,
            other => other,
        }),
        14 => Action::ToggleFullscreen,
        // By id, off the same wire as the others: usually a live window,
        // sometimes a stale or wild one.
        15 => Action::SetFullscreen {
            id: random_window(rng, windows),
            fullscreen: rng.chance(60),
        },
        26 => Action::ToggleMaximize,
        27 => Action::SetMaximized {
            id: random_window(rng, windows),
            maximized: rng.chance(60),
        },
        16 => Action::ToggleFloating,
        17 => Action::SetFloating {
            id: random_window(rng, windows),
            floating: rng.chance(60),
        },
        18 => Action::ToggleFloatingFocus,
        // Off the IPC wire (and a pointer drag): usually a floating window
        // and a plausible spot, sometimes anything at all.
        19 | 20 => {
            let id = target(rng);
            let (x, y) = random_point(rng, &areas);
            Action::MoveFloating { id, x, y }
        }
        21 | 22 => Action::ResizeFloating {
            id: target(rng),
            size: random_float_size(rng).unwrap_or(Size::new(-1, i32::MIN)),
            edges: Edges {
                left: rng.chance(40),
                right: rng.chance(40),
                top: rng.chance(40),
                bottom: rng.chance(40),
            },
        },
        // The positional cross-output halves (see
        // `Action::FocusOutputIndex`): usually a live position, sometimes a
        // wild one off the same wire -- and the window must survive all of
        // them (an out-of-range index does nothing).
        24 => Action::FocusOutputIndex(match rng.below(8) {
            0 => usize::MAX,
            1 => usize::MAX / 2,
            other => other,
        }),
        25 => Action::MoveFocusedWindowToOutputIndex(match rng.below(8) {
            0 => usize::MAX,
            1 => usize::MAX / 2,
            other => other,
        }),
        // The stepping cross-output halves (see
        // `Action::FocusOutputDirection`): a direction off the same wire,
        // and the window must survive every step including the wrap (a lone
        // output steps nowhere).
        28 => Action::FocusOutputDirection(horizontal),
        29 => Action::MoveWindowToOutputDirection(horizontal),
        // The output-targeted workspace switch: usually a live output and
        // a plausible position, sometimes a stale id or a wild index off
        // the same wire -- and the session must survive all of them (an
        // unknown id or an out-of-range index does nothing, not even
        // moving focus).
        23 => Action::FocusOutputWorkspaceIndex {
            output: random_output(rng, outputs),
            index: match rng.below(8) {
                0 => usize::MAX,
                1 => usize::MAX / 2,
                other => other,
            },
        },
        _ => Action::CloseFocused,
    }
}

/// A point a move might ask for: usually somewhere on one of the outputs
/// (often another one than the window's), sometimes near or between them,
/// sometimes i32-extreme.
fn random_point(rng: &mut Rng, areas: &[Rect]) -> (i32, i32) {
    match rng.below(8) {
        0 => (i32::MIN, i32::MAX),
        1 => (i32::MAX, i32::MIN),
        2 | 3 => (rng.size(6500) - 500, rng.size(1600) - 200),
        _ if !areas.is_empty() => {
            let area = areas[rng.below(areas.len())];
            (
                area.x.saturating_add(rng.size(area.w.max(1) as usize)),
                area.y.saturating_add(rng.size(area.h.max(1) as usize)),
            )
        }
        _ => (0, 0),
    }
}

/// Usually one of the live windows, sometimes a stale or wild id -- a window
/// id comes off the IPC and Wayland wires as an unbounded number.
fn random_window(rng: &mut Rng, windows: &[WindowId]) -> WindowId {
    match rng.below(8) {
        0 => WindowId(u64::MAX),
        1 => WindowId(u64::MAX / 2),
        _ if !windows.is_empty() => windows[rng.below(windows.len())],
        _ => WindowId(1),
    }
}

/// Usually one of the live outputs, sometimes a plausible-but-unknown id or
/// a wild one: an output id comes off the IPC wire as an unbounded number,
// like a workspace index.
fn random_output(rng: &mut Rng, outputs: &[OutputId]) -> OutputId {
    match rng.below(8) {
        0 => OutputId(u64::MAX),
        1 => OutputId(u64::MAX / 2),
        2 => OutputId(999),
        _ if !outputs.is_empty() => outputs[rng.below(outputs.len())],
        _ => OutputId(1),
    }
}

/// One step of the randomized sequence: an event a platform might report or
/// an action a user or agent might ask for.
#[derive(Debug)]
enum Step {
    Event(Event),
    Action(Action),
    /// An output leaving with its eviction record kept, like the shell files
    /// it under a connector identity for a later restore.
    Evict(OutputId),
    /// A restore of a kept record onto a live output: a monitor coming back
    /// under a fresh id, or onto an output that never lost anything (which
    /// must still hold the invariants).
    Restore {
        record: usize,
        target: OutputId,
    },
    /// A monitor coming back under a fresh id: a new output, then a kept
    /// record restored onto it.
    Replug {
        record: usize,
    },
}

impl Step {
    /// Whether this step, applied to `world`, can only touch floating
    /// windows -- so every tiled window's rect must come out of it exactly
    /// as it went in ("floating windows never change the strip").
    fn floating_only(&self, world: &World) -> bool {
        let floating = |id: &WindowId| {
            world.is_floating(*id) && !world.is_fullscreen(*id) && !world.is_maximized(*id)
        };
        // Focusing a floating window elsewhere switches workspace or output,
        // which re-scrolls that strip: not floating-only.
        let here = |id: &WindowId| {
            floating(id)
                && world.locate(*id).is_some_and(|loc| {
                    loc.output == world.focused_output
                        && loc.workspace == world.outputs[loc.output].active
                })
        };
        match self {
            Step::Event(Event::FrameObserved { id, .. }) => floating(id),
            Step::Event(Event::FocusObserved { id }) => here(id),
            Step::Action(Action::FocusWindowId(id)) => here(id),
            Step::Action(Action::ToggleFloatingFocus) => true,
            Step::Action(Action::FocusWindow(_)) => world.floating_has_focus(),
            // Even onto another output: the strips it leaves and joins are
            // not changed by a floating window going.
            Step::Action(Action::MoveFloating { id, .. } | Action::ResizeFloating { id, .. }) => {
                floating(id)
            }
            _ => false,
        }
    }

    /// Whether this step, applied to `world`, must leave
    /// `World::focused_window` alone -- or hand it only to a dialog that now
    /// covers it (checked where this is used): `set-floating`/`set-maximized` on a
    /// window that is not the focused one (neither moves focus), and a window
    /// opening without focus -- while some window has focus to keep (a window
    /// opening into a workspace with nothing on it is that workspace's focus,
    /// there being nothing else).
    fn keeps_focus(&self, world: &World) -> bool {
        if world.focused_window().is_none() {
            return false;
        }
        match self {
            Step::Action(Action::SetFloating { id, .. } | Action::SetMaximized { id, .. }) => {
                world.focused_window() != Some(*id)
            }
            Step::Event(Event::WindowOpened { focus, .. }) => !focus,
            _ => false,
        }
    }
}

fn random_step(
    world: &mut World,
    rng: &mut Rng,
    next_id: &mut u64,
    stashed: usize,
    evict_steps: &mut u64,
    restore_steps: &mut u64,
) -> Step {
    let windows: Vec<WindowId> = world.windows().into_iter().map(|(id, _)| id).collect();
    let areas = world.outputs();
    let outputs: Vec<OutputId> = areas.iter().map(|&(id, _)| id).collect();
    // An output leaving with its eviction record kept, and a kept record
    // restored onto a live output: the evict → switch → restore shape, as
    // the shell drives it. A few percent of steps, so the tree still spends
    // most of its time in the shapes the counters below are tuned against.
    if !outputs.is_empty() && rng.chance(2) {
        *evict_steps += 1;
        return Step::Evict(outputs[rng.below(outputs.len())]);
    }
    if stashed > 0 && !outputs.is_empty() && rng.chance(3) {
        *restore_steps += 1;
        if rng.chance(75) {
            return Step::Replug {
                record: rng.below(stashed),
            };
        }
        return Step::Restore {
            record: rng.below(stashed),
            target: outputs[rng.below(outputs.len())],
        };
    }
    let floating: Vec<WindowId> = windows
        .iter()
        .copied()
        .filter(|id| world.is_floating(*id))
        .collect();
    *next_id += 1;
    let event = match rng.below(16) {
        0 | 1 => Event::WindowOpened {
            id: WindowId(*next_id),
            info: random_info(rng, &windows),
            output: None,
            focus: rng.chance(80),
        },
        2 if !windows.is_empty() => Event::WindowClosed {
            id: windows[rng.below(windows.len())],
        },
        3 if rng.chance(20) => Event::OutputAdded {
            id: OutputId(*next_id),
            area: random_area(rng),
        },
        4 if !outputs.is_empty() && rng.chance(15) => Event::OutputRemoved {
            id: outputs[rng.below(outputs.len())],
        },
        5 if !outputs.is_empty() => Event::OutputChanged {
            id: outputs[rng.below(outputs.len())],
            area: random_area(rng),
        },
        6 if !windows.is_empty() => Event::FrameObserved {
            id: windows[rng.below(windows.len())],
            requested: Size::new(rng.size(2000), rng.size(1200)),
            actual: Size::new(rng.size(6000), rng.size(4000)),
        },
        7 if !windows.is_empty() => Event::FocusObserved {
            id: windows[rng.below(windows.len())],
        },
        8 if !windows.is_empty() => Event::WindowChanged {
            id: windows[rng.below(windows.len())],
            info: random_info(rng, &windows),
        },
        9 if !outputs.is_empty() => {
            let (id, area) = areas[rng.below(areas.len())];
            Event::OutputUsableAreaChanged {
                id,
                // Half the time the reservation goes away (a bar exits),
                // so outputs spend time with room to move windows in.
                area: if rng.chance(50) {
                    area
                } else {
                    random_usable_area(rng)
                },
            }
        }
        10 => Event::FullscreenRequested {
            id: random_window(rng, &windows),
            fullscreen: rng.chance(60),
        },
        13 => Event::MaximizeRequested {
            id: random_window(rng, &windows),
            maximized: rng.chance(60),
        },
        // Floating as a window maps: most often the one that just opened,
        // which is the shape a platform produces.
        11 | 12 => Event::FloatingRequested {
            id: if rng.chance(50) {
                WindowId(*next_id - 1)
            } else {
                random_window(rng, &windows)
            },
            floating: rng.chance(80),
            size: random_float_size(rng),
        },
        _ => return Step::Action(random_action(rng, &windows, &floating, &areas)),
    };
    Step::Event(event)
}

fn apply_step(world: &mut World, step: Step, stashed: &mut Vec<EvictedOutput>, next_id: &mut u64) {
    match step {
        Step::Event(event) => {
            let _ = world.handle_event(event);
        }
        Step::Action(action) => {
            world.handle_action(action);
        }
        Step::Evict(id) => {
            if let Some(evicted) = world.evict_output(id) {
                // Bounded like the shell's map of displaced outputs: a
                // monitor per entry, and there are never many monitors.
                if stashed.len() >= 4 {
                    stashed.remove(0);
                }
                stashed.push(evicted);
            }
        }
        Step::Restore { record, target } => {
            if let Some(evicted) = stashed.get(record) {
                // Cloned, so the record survives for a later restore: a
                // restore must hold the invariants however often it runs.
                world.restore_output(target, evicted.clone());
            }
        }
        Step::Replug { record } => {
            // A monitor coming back under a fresh id: a new output, then the kept
            // record onto it. New outputs also keep this driver multi-output against
            // the evictions draining them.
            *next_id += 1;
            let id = OutputId(*next_id);
            world.handle_event(Event::OutputAdded {
                id,
                area: Rect::new(0, 0, 1000, 600),
            });
            if let Some(evicted) = stashed.get(record) {
                world.restore_output(id, evicted.clone());
            }
        }
    }
}

/// Every tiled window's rect, in arrangement order.
fn tiled_rects(world: &World) -> Vec<(WindowId, Rect)> {
    world
        .arrange()
        .placements
        .iter()
        .filter(|p| !p.floating)
        .map(|p| (p.id, p.rect))
        .collect()
}

/// Checks every invariant, and returns how many tiled `active_strip`
/// entries had their width and place compared against the arrangement, so a
/// caller can tell that comparison ran rather than passing vacuously (it
/// skips fullscreen, maximized and floating columns, and an empty strip has
/// none to compare).
pub(super) fn assert_invariants(world: &World) -> usize {
    let mut placed = world.unplaced.clone();
    for output in &world.outputs {
        // Whatever a platform reported, an output's usable area is always a
        // sub-rectangle of the output itself -- otherwise the layout would be
        // placing windows off the screen it thinks it is filling.
        assert_eq!(
            output.usable,
            output.usable.intersection(output.area),
            "usable area escaped its output"
        );
        let count = output.workspaces.len();
        assert!(output.active < count, "active workspace out of range");
        assert!(
            output.workspaces[count - 1].is_empty(),
            "last workspace must be empty"
        );
        for (index, ws) in output.workspaces.iter().enumerate() {
            assert!(
                !ws.is_empty() || index == output.active || index + 1 == count,
                "stray empty workspace at {index}"
            );
            assert!(
                ws.columns.is_empty() || ws.focused < ws.columns.len(),
                "focused column out of range"
            );
            // The floating layer's focus flag never outlives the layer.
            assert!(
                !ws.floating_focused || !ws.floating.is_empty(),
                "floating focus on an empty floating layer"
            );
            for id in &ws.floating {
                assert!(
                    world.is_floating(*id),
                    "{id:?} in a floating layer, not floating"
                );
                placed.push(*id);
            }
            for column in &ws.columns {
                assert!(!column.windows.is_empty(), "empty column");
                // A fullscreen or maximized window is always its column's
                // focused window -- and so there is at most one of each per
                // column.
                for (index, id) in column.windows.iter().enumerate() {
                    assert!(
                        index == column.focused || !world.is_fullscreen(*id),
                        "fullscreen window {id:?} is not its column's focused one"
                    );
                    assert!(
                        index == column.focused || !world.is_maximized(*id),
                        "maximized window {id:?} is not its column's focused one"
                    );
                }
                assert!(
                    column.focused < column.windows.len(),
                    "focused window out of range"
                );
                assert!(
                    column.preset < world.config.column_widths.len(),
                    "preset out of range"
                );
                for id in &column.windows {
                    assert!(
                        !world.is_floating(*id),
                        "floating window {id:?} in a column"
                    );
                }
                placed.extend(column.windows.iter().copied());
            }
        }
    }
    placed.sort();
    let mut known: Vec<WindowId> = world.windows.keys().copied().collect();
    known.sort();
    assert_eq!(
        placed, known,
        "every window must be in the tree exactly once"
    );
    assert!(world.outputs.is_empty() || world.focused_output < world.outputs.len());
    let arrangement = world.arrange();
    // `active_strip` (a bar's minimap, scoot's `columns` event) agrees with
    // the arrangement: one entry per column of the active workspace, each
    // as wide as its focused window is placed and at the place the strip's
    // scroll puts it (fullscreen and maximized columns are placed against
    // the whole output or the usable area instead, so only their width is
    // a share of the view).
    let mut strip = Vec::new();
    let mut strip_entries_checked = 0;
    for output in &world.outputs {
        let summary = world
            .active_strip(output.id, &mut strip)
            .expect("a known output has a strip");
        let ws = &output.workspaces[output.active];
        assert_eq!(strip.len(), ws.columns.len(), "a strip entry per column");
        assert_eq!(summary.workspace, output.active);
        assert_eq!(
            summary.focused,
            (!ws.columns.is_empty()).then_some(ws.focused)
        );
        assert_eq!(summary.view_x, ws.view_x);
        let usable = output.usable.inset(world.config.gap);
        for (entry, column) in strip.iter().zip(&ws.columns) {
            assert_eq!(entry.windows, column.windows.len());
            assert_eq!(entry.window, column.windows[column.focused]);
            let placed = arrangement
                .get(entry.window)
                .expect("a column's window is arranged");
            if placed.fullscreen || placed.maximized || placed.floating {
                continue;
            }
            assert_eq!(
                entry.width, placed.rect.w,
                "strip width of {:?}",
                entry.window
            );
            assert_eq!(
                usable
                    .x
                    .saturating_add(entry.x)
                    .saturating_sub(summary.view_x),
                placed.rect.x,
                "strip place of {:?}",
                entry.window
            );
            strip_entries_checked += 1;
        }
    }
    // The drawing order reorders floating windows; it must neither lose nor
    // repeat one.
    let mut arranged: Vec<WindowId> = arrangement.placements.iter().map(|p| p.id).collect();
    arranged.sort();
    let mut in_tree: Vec<WindowId> = world
        .windows
        .keys()
        .copied()
        .filter(|id| !world.unplaced.contains(id))
        .collect();
    in_tree.sort();
    assert_eq!(
        arranged, in_tree,
        "every placed window is arranged exactly once"
    );
    // A visible floating window is drawn above each of its floating
    // ancestors on its workspace -- followed through floating parents on
    // the same workspace, at any depth (see `floating_order.rs`); a chain
    // that loops back to the window is skipped (one of its links is
    // dropped, so no order can satisfy every window in it). Two shapes the
    // walk cannot mirror, both from adversarial transient links a client
    // may legally set, are skipped the same way: a repeat anywhere on the
    // walked chain (the drawing order drops the link that closes the loop,
    // wherever it sits), and a placement on a parent cycle of its own (the
    // walk stops at the first non-floating link, but the drawing order
    // still lifts a dialog of the covering window above it through tiled
    // windows -- see `a_dialog_on_a_parent_cycle_still_draws_above`).
    let at = |id: WindowId| arrangement.placements.iter().position(|p| p.id == id);
    for placement in arrangement
        .placements
        .iter()
        .filter(|p| p.floating && p.visible)
    {
        let Some(home) = world.locate(placement.id) else {
            continue;
        };
        if world.descends_from(placement.id, placement.id) {
            continue;
        }
        let mut ancestors = Vec::new();
        let mut current = placement.id;
        let mut looped = false;
        for _ in 0..world.windows.len() {
            let Some(parent) = world.window_info(current).and_then(|info| info.parent) else {
                break;
            };
            if parent == placement.id || ancestors.contains(&parent) {
                looped = true;
                break;
            }
            let same_layer = world.is_floating(parent)
                && world.locate(parent).is_some_and(|loc| {
                    loc.output == home.output && loc.workspace == home.workspace
                });
            if !same_layer {
                break;
            }
            ancestors.push(parent);
            current = parent;
        }
        if looped {
            continue;
        }
        for ancestor in ancestors {
            assert!(
                at(ancestor) < at(placement.id),
                "{placement:?} drawn under its ancestor {ancestor:?}"
            );
        }
    }
    for placement in &arrangement.placements {
        assert!(
            placement.rect.w >= 1 && placement.rect.h >= 1,
            "{placement:?}"
        );
        assert_eq!(
            placement.fullscreen,
            world.is_fullscreen(placement.id),
            "{placement:?}"
        );
        assert_eq!(
            placement.maximized,
            world.is_maximized(placement.id) && !world.is_fullscreen(placement.id),
            "{placement:?}"
        );
        assert_eq!(
            placement.floating,
            world.is_floating(placement.id),
            "{placement:?}"
        );
        // What the core asks a window for is its rect for everything the
        // layout sizes, and never bigger than the output for a floating one.
        if !placement.floating || placement.fullscreen || placement.maximized {
            assert_eq!(
                placement.requested,
                Some(placement.rect.size()),
                "{placement:?}"
            );
        }
        if let Some(requested) = placement.requested {
            assert!(requested.w >= 1 && requested.h >= 1, "{placement:?}");
        }
        // A visible floating window lies inside its output's usable area --
        // unless it is maximized: its frame is the gap-inset usable area
        // floored at 1px an axis, which a degenerate (empty) usable area
        // cannot contain. The maximized loop below pins that frame instead.
        if placement.floating && placement.visible && !placement.fullscreen && !placement.maximized
        {
            let usable = world
                .outputs
                .iter()
                .find(|o| o.id == placement.output)
                .map(|o| o.usable)
                .expect("placed on a known output");
            assert_eq!(
                placement.rect.intersection(usable),
                placement.rect,
                "{placement:?} escapes {usable:?}"
            );
        }
    }
    // A covering window covers its output exactly, and nothing else on that
    // output shows. (`Rect::new` sizes are floored at 1 in the placement, so
    // compare against the non-degenerate outputs `random_area` produces.)
    for output in &world.outputs {
        let Some(covering) = world.fullscreen_on(output.id) else {
            continue;
        };
        for placement in arrangement
            .placements
            .iter()
            .filter(|p| p.output == output.id)
        {
            if placement.id == covering {
                assert!(placement.visible, "covering {placement:?} is not visible");
                assert_eq!(placement.rect, output.area, "covering {placement:?}");
            } else if placement.floating
                && !placement.fullscreen
                && world.descends_from(placement.id, covering)
            {
                // Its own dialogs stay up, above it.
                if placement.visible {
                    let at = |id| arrangement.placements.iter().position(|p| p.id == id);
                    assert!(
                        at(placement.id) > at(covering),
                        "{placement:?} under its parent"
                    );
                }
            } else {
                assert!(
                    !placement.visible,
                    "{placement:?} shows beside {covering:?}"
                );
            }
        }
    }
    // Nothing visible in the strip overlaps anything else visible in it on
    // the same output -- in particular a fullscreen window scrolled beside
    // the focused column must keep to its own slot. (Floating windows are
    // above the strip by design.)
    let visible: Vec<_> = arrangement
        .placements
        .iter()
        .filter(|p| p.visible && !p.floating)
        .collect();
    for (i, a) in visible.iter().enumerate() {
        for b in &visible[i + 1..] {
            if a.output == b.output {
                let overlap = a.rect.intersection(b.rect);
                assert!(overlap.w == 0 || overlap.h == 0, "{a:?} overlaps {b:?}");
            }
        }
    }
    // And `fullscreen_on` is exactly "the active workspace's focused window
    // is fullscreen" -- nothing covers that should not.
    for output in &world.outputs {
        let focused = output.active_workspace().focused_window();
        let expected = focused.filter(|id| world.is_fullscreen(*id));
        assert_eq!(world.fullscreen_on(output.id), expected);
    }
    // And `maximized_on` is exactly "the active workspace's focused window
    // is maximized and no fullscreen window outranks it".
    for output in &world.outputs {
        let focused = output.active_workspace().focused_window();
        let expected = focused.filter(|id| world.is_maximized(*id) && !world.is_fullscreen(*id));
        assert_eq!(world.maximized_on(output.id), expected);
    }
    // A maximized window fills the usable area exactly while it covers, and
    // is visible. A floating cover hides what is below it except its own
    // dialogs (like a fullscreen cover); a tiled one hides the strip but
    // stays under the whole floating layer.
    let gap = world.config().gap;
    for output in &world.outputs {
        let Some(covering) = world.maximized_on(output.id) else {
            continue;
        };
        assert!(
            world.fullscreen_on(output.id).is_none(),
            "fullscreen and maximized cover {covering:?} at once"
        );
        let usable = output.usable.inset(gap);
        // The placement floors degenerate sizes at 1 (like the fullscreen
        // cover, which never meets one: `random_area` is always real, but a
        // reported usable area can be empty).
        let frame = Rect::new(usable.x, usable.y, usable.w.max(1), usable.h.max(1));
        let covering_floats = world.is_floating(covering);
        for placement in arrangement
            .placements
            .iter()
            .filter(|p| p.output == output.id)
        {
            if placement.id == covering {
                assert!(placement.visible, "covering {placement:?} is not visible");
                assert_eq!(placement.rect, frame, "covering {placement:?}");
            } else if covering_floats
                && placement.floating
                && !placement.fullscreen
                && world.descends_from(placement.id, covering)
            {
                // Its own dialogs stay up, above it -- maximized ones too:
                // they fill only the usable area, above their parent. (A
                // fullscreen one would have taken the focus: checked below.)
                if placement.visible {
                    let at = |id| arrangement.placements.iter().position(|p| p.id == id);
                    assert!(
                        at(placement.id) > at(covering),
                        "{placement:?} under its parent"
                    );
                }
            } else if covering_floats || !placement.floating {
                assert!(
                    !placement.visible,
                    "{placement:?} shows beside {covering:?}"
                );
            }
        }
    }
    // No output's focused window is one its own dialog covers: focus moves on
    // to a fullscreen dialog -- or a maximized one, over a parent that is not
    // fullscreen -- wherever it lands (see `dialog_focus.rs`). Parent links
    // that loop are left out: there each window is the other's dialog.
    for output in &world.outputs {
        let ws = output.active_workspace();
        let Some(focused) = ws.focused_window() else {
            continue;
        };
        let parent_fullscreen = world.is_fullscreen(focused);
        for &id in &ws.floating {
            let covers = id != focused
                && (world.is_fullscreen(id) || (!parent_fullscreen && world.is_maximized(id)))
                && world.descends_from(id, focused)
                && !world.descends_from(focused, id);
            assert!(!covers, "focused {focused:?} is under its dialog {id:?}");
        }
    }
    // So the focused window shows, with no exception for a covering dialog: a
    // tiled one always, a floating one once it has a size and room to show.
    if let Some(focused) = world.focused_window() {
        let placement = arrangement
            .get(focused)
            .expect("the focused window is placed");
        let output = &world.outputs[world.focused_output];
        let usable = output.usable.inset(gap);
        let can_show = placement.fullscreen
            || placement.maximized
            || if placement.floating {
                world.windows.get(&focused).is_some_and(|window| {
                    let placed = floating_rect(window, output);
                    placed.sized && placed.fits
                })
            } else {
                usable.w > 0 && usable.h > 0
            };
        assert!(
            placement.visible || !can_show,
            "focused {placement:?} is hidden"
        );
    }
    strip_entries_checked
}

#[test]
fn random_sequences_keep_the_tree_consistent() {
    // How many steps ended with some output covered by a fullscreen window,
    // so the fullscreen invariants above are known to have been exercised
    // rather than passing vacuously.
    let mut covered_steps = 0;
    // Likewise for floating: steps ending with a floating window on screen,
    // steps that ended with the floating layer focused, and floating-only
    // steps whose strip was compared before and after.
    let (mut floating_steps, mut floating_focus_steps, mut strip_checks) = (0, 0, 0);
    let mut focus_checks = 0;
    // And for moving and resizing: steps that moved or resized a floating
    // window, moves that carried one to another output, and steps ending
    // with a visible dialog drawn over a visible floating parent.
    let (mut geometry_steps, mut transfers, mut lifted_steps) = (0, 0, 0);
    // And for evictions: scheduled evict and restore steps, so the
    // evict → switch → restore shape is known to have been exercised
    // rather than passing vacuously.
    let (mut evict_steps, mut restore_steps) = (0, 0);
    // And for `active_strip`: tiled strip entries whose width and place
    // were compared against the arrangement.
    let mut strip_entries = 0;
    for seed in 1..=24 {
        let mut rng = Rng(seed);
        let mut world = World::new(config());
        let mut next_id = 0;
        // Eviction records the shell would file under connector identities,
        // for the scheduled restores below.
        let mut stashed: Vec<EvictedOutput> = Vec::new();
        for step in 0..2600 {
            let random = random_step(
                &mut world,
                &mut rng,
                &mut next_id,
                stashed.len(),
                &mut evict_steps,
                &mut restore_steps,
            );
            let strip_before = random
                .floating_only(&world)
                .then(|| (tiled_rects(&world), format!("{random:?}")));
            let focus_before = random
                .keeps_focus(&world)
                .then(|| (world.focused_window(), format!("{random:?}")));
            let geometry_of = match &random {
                Step::Action(
                    Action::MoveFloating { id, .. } | Action::ResizeFloating { id, .. },
                ) => world.floating_geometry(*id).map(|g| (*id, g)),
                _ => None,
            };
            apply_step(&mut world, random, &mut stashed, &mut next_id);
            if let Some((id, before)) = geometry_of {
                let after = world.floating_geometry(id);
                if after != Some(before) {
                    geometry_steps += 1;
                }
                if after.is_some_and(|g| g.output != before.output) {
                    transfers += 1;
                }
            }
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                assert_invariants(&world)
            })) {
                Ok(checked) => strip_entries += checked,
                Err(_) => panic!("invariant broken with seed {seed} at step {step}"),
            }
            if let Some((before, what)) = focus_before {
                // Focus may still move on to a dialog that now covers the
                // window it was on: a dialog made fullscreen or maximized by
                // id, say (see `dialog_focus.rs`).
                let now = world.focused_window();
                let to_covering_dialog = match (before, now) {
                    (Some(before), Some(now)) => {
                        now != before
                            && world.is_floating(now)
                            && world.descends_from(now, before)
                            && (world.is_fullscreen(now)
                                || (!world.is_fullscreen(before) && world.is_maximized(now)))
                    }
                    _ => false,
                };
                assert!(
                    now == before || to_covering_dialog,
                    "{what} moved focus from {before:?} to {now:?} (seed {seed}, step {step})"
                );
                focus_checks += 1;
            }
            if let Some((before, what)) = strip_before {
                assert_eq!(
                    tiled_rects(&world),
                    before,
                    "{what} moved the strip (seed {seed}, step {step})"
                );
                strip_checks += 1;
            }
            if world
                .outputs
                .iter()
                .any(|output| world.fullscreen_on(output.id).is_some())
            {
                covered_steps += 1;
            }
            if world
                .arrange()
                .placements
                .iter()
                .any(|p| p.floating && p.visible)
            {
                floating_steps += 1;
            }
            if world.floating_has_focus() {
                floating_focus_steps += 1;
            }
            let arranged = world.arrange();
            let shown = |id: WindowId| {
                arranged
                    .get(id)
                    .is_some_and(|p| p.floating && p.visible && !p.fullscreen)
            };
            if arranged.placements.iter().any(|p| {
                shown(p.id)
                    && world
                        .window_info(p.id)
                        .and_then(|info| info.parent)
                        .is_some_and(|parent| parent != p.id && shown(parent))
            }) {
                lifted_steps += 1;
            }
        }
    }
    assert!(
        geometry_steps > 200,
        "only {geometry_steps} steps moved or resized a floating window"
    );
    assert!(
        transfers > 20,
        "only {transfers} moves carried a window to another output"
    );
    assert!(
        lifted_steps > 400,
        "only {lifted_steps} steps showed a dialog over a floating parent"
    );
    assert!(
        covered_steps > 1000,
        "only {covered_steps} steps had a covering fullscreen window"
    );
    assert!(
        floating_steps > 1000,
        "only {floating_steps} steps had a visible floating window"
    );
    assert!(
        floating_focus_steps > 1000,
        "only {floating_focus_steps} steps had the floating layer focused"
    );
    assert!(
        strip_checks > 500,
        "only {strip_checks} floating-only steps were checked"
    );
    assert!(
        focus_checks > 500,
        "only {focus_checks} focus-keeping steps were checked"
    );
    assert!(
        evict_steps > 500,
        "only {evict_steps} steps evicted an output"
    );
    assert!(
        strip_entries > 100_000,
        "only {strip_entries} active_strip entries were compared"
    );
    assert!(
        restore_steps > 500,
        "only {restore_steps} steps restored an evicted output"
    );
}

/// A chain of floating dialogs far deeper than any real one (40), with the
/// root raised over all of them and random raises in between: every window
/// is drawn above its parent at every step (PR #243's review found window 18
/// drawn under window 17 past a 16-step bound).
#[test]
fn a_deep_dialog_chain_draws_every_window_above_its_parent() {
    let mut world = World::new(config());
    world.handle_event(Event::OutputAdded {
        id: OutputId(1),
        area: Rect::new(0, 0, 1000, 600),
    });
    for id in 1..=40u64 {
        world.handle_event(Event::WindowOpened {
            id: WindowId(id),
            info: WindowInfo {
                parent: (id > 1).then(|| WindowId(id - 1)),
                ..WindowInfo::default()
            },
            output: None,
            focus: true,
        });
        world.handle_event(Event::FloatingRequested {
            id: WindowId(id),
            floating: true,
            size: None,
        });
        world.handle_event(Event::FrameObserved {
            id: WindowId(id),
            requested: Size::default(),
            actual: Size::new(100, 100),
        });
    }
    let mut rng = Rng(7);
    for step in 0..200 {
        let raise = WindowId(if step == 0 {
            1
        } else {
            1 + rng.below(40) as u64
        });
        world.handle_event(Event::FocusObserved { id: raise });
        assert_invariants(&world);
        let order: Vec<u64> = world
            .arrange()
            .placements
            .iter()
            .filter(|p| p.floating)
            .map(|p| p.id.0)
            .collect();
        assert_eq!(
            order,
            (1..=40).collect::<Vec<_>>(),
            "after raising {raise:?}"
        );
    }
}
