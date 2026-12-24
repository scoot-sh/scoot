# The bar in Blood: scootbar

What `scootbar/` holds since it was taken apart and rebuilt, what is proven, and
what is missing. Its modules one by one: `PORT.md`; tray, media and bluetooth:
`BAR-DBUS.md`.

## What is there

- **Modules are an enum** (`module.blood`): every place that tells them apart is a
  `match` that must name them all. The numbers and the `if m == ...` chains are gone.
- **`bar.blood` went from 2083 lines to 176.** What it did is split by what changes
  together: `wayland`, `surfaces`, `pointer` and `hands` (input), `modules` (sources),
  `painter`, `answers` and `report` (messages), `reload`.
- **Pure cores**, tested without a compositor: `layout`, `region` (where clicks
  land), `chrome` (spacing, shadows, chips), `outputs`, `pointer`, `link`, `request`.
- **New:** islands, separators, chips, shadows, gradient fill, the workspace dots,
  per-output settings, `%Z` and other zones, state colors where a bar can show them,
  picture icons (PNG), icon viewboxes and arcs, `daemon --check`, `msg toast` and
  `msg reload --look`.

## Checks

In the VM, from `blood/`. The Rust bar runs twice each time; the second is the control.

| Script | Screenshots | Rust against itself | Blood differs |
|---|---|---|---|
| `bench/windows.sh` | 37 | 0 | 3, by 2 to 4 pixels |
| `bench/custom.sh` | 18 | 0 | 0; 98 configs taken or refused alike |
| `bench/bell.sh` | 180 | 0 to 3 from run to run | 0 or 1, one that differs in the control too |
| `bench/power.sh` | 96 | 0 | 0 |
| `bench/network.sh` | 54 | 0 | 6 (`plain` 9 to 14: Rust bug 4 in `PORT.md`) |
| `bench/bus-modules.py` | 286 | 0 | 21 (reasons in `BAR-DBUS.md`) |
| `bench/looks.sh` (new) | 500 | 0 | 20, all of the dots: a Rust bug, below |
| `bench/icons.sh` (new) | 6 | 0 | 0 |

The first six were run with the bar as it was before this work too: the same number
of screenshots differ. Replies, events and logs differ where they did: wording, order
and the Rust bugs listed.

- **247 tests** in `scootbar`, 65 in `scootkit`.
- **Damage:** a config with every table and key this bar knows, icon paths, arcs,
  viewboxes and PNG files, spoiled at random: taken or refused, never a crash.
- **No allocation** when a warm bar is measured, placed and painted, in six looks
  (`painter_tests.blood`, `@budget(max_heap_allocs: 0)`).
- **29 planted bugs** (`bench/bar-plants.py`): 28 are seen by a test. The first round
  missed 10; tests were added for 9. Still unseen: the size check for a PNG that
  grows while it is read, which needs a race.

## Measured

Shared VM (aarch64, 6 cores), load 5 to 13 while others worked.

| | Rust, as shipped | Blood before | Blood now |
|---|---|---|---|
| processor time per workspace switch, median of 11 | 433 µs | 660 µs | 311 µs |
| memory (PSS) | 4.4 MB | 2.2 MB | 2.4 MB |
| release build from nothing | 230 s | 23 s | 37 s |
| after an edit | 151 s | not measured | 4.5 s |
| binary | 3.5 MB | 1.9 MB | 2.0 MB |

The Rust build holds popups, tooltips, tray menus and looks as well, which Blood has not
got, so its build times and size are not for the same work.

All 245 tests take 36 s from nothing and 8.6 s after an edit. Rust's tests were not
timed here (`BAR-DBUS.md` has them: 213 s of processor time to build).

A workspace switch first cost what it costs the Rust bar. Two things made it cheaper:
the ground is laid four pixels at a time, and a title that comes or goes has only its
own stretch painted again (`shift.blood`), not the whole bar. The switch was measured
again after that, all bars in turn; the rest of the table was not.

**Where Blood does not win:** Rust's `fast-release` profile was not measured again; `PORT.md` has it at 2.6 s after an
edit, faster than Blood here.

## What Blood made better

- A new module that some `match` forgets does not compile.
- One allocation in painting fails a test, in any look.
- A module painted alone, or a bar in strips, is shown to be the same pixels as the whole.
- Clicks land exactly on the pixels that are drawn: one test holds the two together.
- The dots are drawn where the module is.

## Still shaped like Rust, or missing

Waits for the shared UI choice or `scoot-look`:

- Popups, tooltips, tray menus, looks and look layers.
- **Color fades** are only seen with look layers. The `motion` keys are refused.
- **The toast** is a popup: `msg toast` is sent and answered, nothing is drawn.
  `reload --look` is sent; without looks there is nothing to read again.
- `state-pressed` is read but has nothing to color without popups.
- **Font weight and fallback fonts**: the variable-font code is in
  `scootui/draw/font.blood`; `scootkit.font` has none, and a second copy is not wanted.

Missing for no such reason:

- The `daemon` flags that override the config (`--height`, `--left`, `--outputs` and so
  on), and the help pages.
- A picture icon is held twice, by the config and the painter: up to 4 MB each at
  1024 by 1024.
- A changed `font-size` restarts the modules when there is an `[output]` table.
- `tray`, `media` and `bluetooth` are as `BAR-DBUS.md` says: flags where enums belong.

Not tested: a real multi-monitor machine or GPU session; outputs were headless ones.

## Found in the Rust bar

1. **Workspace dots are drawn at the bar's left edge, not where the module is**:
   `draw_dots` ignores its `x`. With a padding of 8 they are 8 pixels off
   (`bench/looks.sh`, case `dots-look`). Blood's, moved by those 8, match but for 4
   corner pixels.

## Shared files changed

`scootkit/tile.blood` (`covered` is public, `fill`, the faster ground),
`scootkit/art.blood` (viewboxes, arcs), `scootkit/font.blood` (a shape past the left edge
no longer smears). New there: `depth.blood`, `arc.blood` and their tests.
