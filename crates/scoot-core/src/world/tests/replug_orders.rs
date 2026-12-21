//! Every order of unplugs and replugs across three monitors: each replugged
//! monitor gets back the windows it had, focus is never stolen, and the tree
//! stays consistent at every step.
//!
//! Monitor A (output 1) stays; monitors B and C each go once and come back
//! once, in all six orders, under every choice of where the focus is just
//! before each unplug (on A, on the leaving monitor, on the other one) and
//! just before each replug (where it is, or on A's own window), with and
//! without a window moved by hand while its monitor is away.
//!
//! One shape is held to less: a chained adoption, where a monitor holding
//! another's adopted block is itself unplugged. The first monitor's record
//! then names an adopter that is gone for good, and its windows go home with
//! the middle monitor instead (`OutputRestored`'s docs say so, and
//! `a_chained_unplug_s_middle_monitor_carries_the_first_one_s_work_home`
//! pins it). Those sequences still run to the end under the invariants and
//! the focus checks at every step; only the came-home checks skip them, and
//! the driver counts them.

use super::invariants::assert_invariants;
use super::*;
use crate::{Action, EvictedOutput, Vertical};

const A: OutputId = OutputId(1);
const B_AREA: Rect = Rect::new(1000, 0, 800, 600);
const C_AREA: Rect = Rect::new(1800, 0, 800, 600);

/// Each monitor's windows as two workspaces of columns: A's, B's and C's.
const LAYOUTS: [[&[u64]; 2]; 3] = [[&[10, 11], &[12]], [&[20, 21], &[22]], [&[30], &[31, 32]]];

/// A's own window, never moved: where the "focus on A's own window" choice
/// puts the focus.
const A_OWN: u64 = 10;

#[derive(Clone, Copy, Debug)]
enum Plug {
    /// Monitor B (0) or C (1) is unplugged.
    Out(usize),
    /// It comes back under a fresh output id.
    In(usize),
}

/// Every order of B and C each going once and coming back once.
const ORDERS: [[Plug; 4]; 6] = {
    use Plug::{In, Out};
    [
        [Out(0), Out(1), In(0), In(1)],
        [Out(0), Out(1), In(1), In(0)],
        [Out(1), Out(0), In(0), In(1)],
        [Out(1), Out(0), In(1), In(0)],
        [Out(0), In(0), Out(1), In(1)],
        [Out(1), In(1), Out(0), In(0)],
    ]
};

/// Where the focus is just before an unplug.
#[derive(Clone, Copy, Debug)]
enum UnplugFocus {
    Stayer,
    Leaving,
    /// The other of B and C; not a choice while it is away.
    Other,
}

/// Where the focus is just before a replug.
#[derive(Clone, Copy, Debug)]
enum ReplugFocus {
    AsIs,
    StayerOwnWindow,
}

/// Which window, if any, the user moves by hand onto its holder's first
/// workspace right after its monitor goes: one of B's, or one of C's.
const HAND_MOVES: [Option<(usize, u64)>; 3] = [None, Some((0, 21)), Some((1, 31))];

/// How one sequence ended.
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    Ran,
    /// An `Other` focus choice with the other monitor away: the same
    /// sequence as another choice, so not run twice.
    Duplicate,
    /// A monitor holding another's block was unplugged (see the module
    /// doc): run to the end under every per-step check, but not held to
    /// each monitor's windows coming home.
    Chained,
}

fn add_output(world: &mut World, id: OutputId, area: Rect) {
    world.handle_event(Event::OutputAdded { id, area });
}

/// One monitor's windows, opened into its two workspaces; leaves the
/// monitor showing its second.
fn populate(world: &mut World, output: OutputId, layout: [&[u64]; 2]) {
    world.handle_action(Action::FocusOutput(output));
    for (index, windows) in layout.iter().enumerate() {
        if index > 0 {
            world.handle_action(Action::FocusWorkspace(Vertical::Down));
        }
        for id in windows.iter() {
            world.handle_event(Event::WindowOpened {
                id: WindowId(*id),
                info: WindowInfo::default(),
                output: Some(output),
                focus: true,
            });
        }
    }
}

/// An output's non-empty workspaces, each its tiled windows in column order
/// then its floating ones, leaving out `skip` (a hand-moved window).
fn layout_of(world: &World, output: OutputId, skip: Option<u64>) -> Vec<Vec<u64>> {
    let o = world.output_index(output).expect("the output is live");
    world.outputs[o]
        .workspaces
        .iter()
        .map(|ws| {
            ws.columns
                .iter()
                .flat_map(|column| column.windows.iter())
                .chain(ws.floating.iter())
                .map(|id| id.0)
                .filter(|id| Some(*id) != skip)
                .collect::<Vec<u64>>()
        })
        .filter(|windows| !windows.is_empty())
        .collect()
}

fn expected(monitor: usize, skip: Option<u64>) -> Vec<Vec<u64>> {
    LAYOUTS[monitor]
        .iter()
        .map(|windows| {
            windows
                .iter()
                .copied()
                .filter(|id| Some(*id) != skip)
                .collect::<Vec<u64>>()
        })
        .filter(|windows| !windows.is_empty())
        .collect()
}

/// What every step must leave: a consistent tree, and a focused window
/// that is on screen.
fn check(world: &World, what: &str) {
    assert_invariants(world);
    if let Some(id) = world.focused_window() {
        assert!(
            world.arrange().get(id).is_some_and(|p| p.visible),
            "{what}: the focused window {id:?} is not visible"
        );
    }
}

/// The windows on the active workspace of `output`.
fn view_of(world: &World, output: OutputId) -> Vec<WindowId> {
    let Some(o) = world.output_index(output) else {
        return Vec::new();
    };
    let ws = &world.outputs[o].workspaces[world.outputs[o].active];
    ws.columns
        .iter()
        .flat_map(|column| column.windows.iter())
        .chain(ws.floating.iter())
        .copied()
        .collect()
}

/// Restores `record` onto the fresh output `id` and checks the focus rule:
/// focus follows a carried window home and is otherwise left where it was,
/// and the adopter keeps its view unless the focus went home or the view
/// emptied.
fn replug(world: &mut World, id: OutputId, area: Rect, record: EvictedOutput, what: &str) {
    add_output(world, id, area);
    check(world, what);
    let focus = world.focused_window();
    let focused_output = world.focused_output();
    let adopter = record.adopted_by;
    let view = adopter.map(|by| view_of(world, by)).unwrap_or_default();
    world.restore_output(id, record);
    check(world, what);
    let carried = focus.is_some_and(|f| world.arrange().get(f).is_some_and(|p| p.output == id));
    assert_eq!(world.focused_window(), focus, "{what}: focus moved");
    if carried {
        assert_eq!(world.focused_output(), Some(id), "{what}: focus not home");
    } else {
        assert_eq!(
            world.focused_output(),
            focused_output,
            "{what}: the replug stole the focused output"
        );
        if let Some(by) = adopter {
            let now = view_of(world, by);
            for wid in view {
                let stayed = world.arrange().get(wid).is_some_and(|p| p.output == by);
                assert!(
                    !stayed || now.contains(&wid),
                    "{what}: the adopter's view moved off {wid:?}"
                );
            }
        }
    }
}

fn run(
    order: [Plug; 4],
    unplug_focus: [UnplugFocus; 2],
    replug_focus: [ReplugFocus; 2],
    hand_move: Option<(usize, u64)>,
) -> Outcome {
    let what = format!("{order:?} {unplug_focus:?} {replug_focus:?} hand {hand_move:?}");
    let mut world = World::new(config());
    // B and C keep their area across a replug, and come back as outputs 4
    // and 5 (ids are never reused).
    let areas = [B_AREA, C_AREA];
    let mut ids = [OutputId(2), OutputId(3)];
    let fresh = [OutputId(4), OutputId(5)];
    add_output(&mut world, A, SCREEN);
    add_output(&mut world, ids[0], areas[0]);
    add_output(&mut world, ids[1], areas[1]);
    populate(&mut world, A, LAYOUTS[0]);
    populate(&mut world, ids[0], LAYOUTS[1]);
    populate(&mut world, ids[1], LAYOUTS[2]);
    world.handle_action(Action::FocusWindowId(WindowId(A_OWN)));
    check(&world, &what);
    assert_eq!(layout_of(&world, A, None), expected(0, None));

    let mut records: [Option<EvictedOutput>; 2] = [None, None];
    let (mut outs, mut ins) = (0, 0);
    let mut chained = false;
    for plug in order {
        match plug {
            Plug::Out(m) => {
                let other = 1 - m;
                let focus = match unplug_focus[outs] {
                    UnplugFocus::Stayer => A,
                    UnplugFocus::Leaving => ids[m],
                    UnplugFocus::Other if records[other].is_some() => return Outcome::Duplicate,
                    UnplugFocus::Other => ids[other],
                };
                world.handle_action(Action::FocusOutput(focus));
                outs += 1;
                // A chained adoption: the other monitor's record names this
                // one as its adopter, which is about to go for good.
                chained |= records[other]
                    .as_ref()
                    .is_some_and(|r| r.adopted_by == Some(ids[m]));
                let record = world.evict_output(ids[m]).expect("the monitor is live");
                check(&world, &what);
                if let Some((_, wid)) = hand_move.filter(|(owner, _)| *owner == m) {
                    world.handle_action(Action::FocusWindowId(WindowId(wid)));
                    world.handle_action(Action::MoveWindowToWorkspaceIndex(0));
                    check(&world, &what);
                }
                records[m] = Some(record);
            }
            Plug::In(m) => {
                if let ReplugFocus::StayerOwnWindow = replug_focus[ins] {
                    world.handle_action(Action::FocusWindowId(WindowId(A_OWN)));
                    check(&world, &what);
                }
                ins += 1;
                let record = records[m].take().expect("unplugged before it comes back");
                ids[m] = fresh[m];
                replug(&mut world, ids[m], areas[m], record, &what);
                // The hand-moved window is left out: it went wherever its
                // holder's windows went, which may be this monitor's when it
                // was moved onto it while it held the other's block.
                let skip = hand_move.map(|(_, wid)| wid);
                if !chained {
                    assert_eq!(
                        layout_of(&world, ids[m], skip),
                        expected(m + 1, skip),
                        "{what}: the replugged monitor did not get its windows back"
                    );
                }
            }
        }
    }
    if chained {
        // Every step above held the invariants and the focus rule; only the
        // came-home checks below do not apply (see the module doc).
        return Outcome::Chained;
    }
    // Everyone is back: each monitor holds what it had, the hand-moved
    // window aside -- which stays off its own monitor, wherever it was put.
    let skip = hand_move.map(|(_, wid)| wid);
    assert_eq!(layout_of(&world, A, skip), expected(0, skip), "{what}: A");
    for (m, id) in ids.iter().enumerate() {
        assert_eq!(
            layout_of(&world, *id, skip),
            expected(m + 1, skip),
            "{what}: monitor {m}"
        );
    }
    if let Some((owner, wid)) = hand_move {
        let home = world
            .arrange()
            .get(WindowId(wid))
            .expect("the hand-moved window is placed")
            .output;
        assert_ne!(
            home, ids[owner],
            "{what}: the hand-moved window was carried home"
        );
    }
    Outcome::Ran
}

#[test]
fn every_order_of_unplugs_and_replugs_brings_each_monitor_s_windows_home() {
    use ReplugFocus::{AsIs, StayerOwnWindow};
    use UnplugFocus::{Leaving, Other, Stayer};
    let (mut ran, mut chained) = (0, 0);
    for (o, order) in ORDERS.iter().enumerate() {
        for hand_move in HAND_MOVES {
            let mut ran_here = 0;
            for first in [Stayer, Leaving, Other] {
                for second in [Stayer, Leaving, Other] {
                    for replug_first in [AsIs, StayerOwnWindow] {
                        for replug_second in [AsIs, StayerOwnWindow] {
                            match run(
                                *order,
                                [first, second],
                                [replug_first, replug_second],
                                hand_move,
                            ) {
                                Outcome::Ran => ran_here += 1,
                                Outcome::Chained => chained += 1,
                                Outcome::Duplicate => {}
                            }
                        }
                    }
                }
            }
            assert!(
                ran_here > 0,
                "order {o} with hand move {hand_move:?} never ran to the end"
            );
            ran += ran_here;
        }
    }
    // Not vacuous: most sequences run to the end, and the chained ones the
    // module doc leaves out are a minority.
    assert!(ran > chained, "{ran} ran, {chained} chained");
    assert!(ran >= 200, "only {ran} sequences ran to the end");
}
