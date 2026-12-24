# How scoot's apps should be drawn: a trial on the launcher

**Use `scootkit` and `scootui` (way C), on the CPU.** Do not build the apps on
`pkg/ui` now. Of the two ways that need no GPU it opens in about half the
time, costs half as much for a key on a calm machine, builds from nothing three
times as fast and needs no C compiler. No way beat Rust's panel on memory or CPU yet, though it draws less
(see the table).

## What was built

One panel, three ways (`bench/ui-trial/`): a search field, 200 entries with icons,
fuzzy matching, keyboard, pointer and an opening motion, as a layer surface on a
headless scoot.

- **A**: `pkg/ui` with its own Linux host and Vulkan.
- **B**: `pkg/ui`'s engine, with a host and CPU painter of ours that repaints only
  what changed. A and B share the panel's code.
- **C**: `scootkit` and `scootui`.

## Measured

2026-12-24, 6-core aarch64 VM, load 2 to 5, medians of 5. CPU is the panel's own.

| | A | B | C | Rust scootlaunch |
|---|---|---|---|---|
| CPU to open | 658 ms | 108 ms | 47 ms | 6.5 ms |
| CPU for a typed key | 8.0 ms | 1.41 ms | 0.74 ms | 0.47 ms |
| CPU for a step down | 8.0 ms | 1.11 ms | 0.74 ms | 0.42 ms |
| CPU for a wheel step | not scrolled | 1.26 ms | 0.59 ms | 0.41 ms |
| First frame | 185 ms | 18 ms | 19 ms | 3 ms |
| Memory (PSS), at rest and used | 161 MB | 6.8 MB | 8.0 MB | 3.9, 4.1 MB |
| Wakeups a second at rest | 1 | 0 | 0 | 0 |
| Release build from nothing | 22.9 s | 33.4 s | 10.2 s | 212 to 231 s |
| Release build after an edit | 3.4 to 4.8 s | 2.5 to 3.6 s | 3.9 to 4.6 s | 111 to 184 s |
| Tests, from nothing | none | 39.7 s | 35.1 s | 306 s |
| Tests, after an edit | none | 30 to 33 s | 11 to 20 s | 105 s |
| Program | 1.4 MB and wgpu | 1.3 MB | 0.6 MB | 3.3 MB |
| Lines of the app | 87 | 85, and 463 of host | 239 | |

Not like for like, so read the last column with care:

- Rust's panel is 520x282 and opens in one frame. The trial's is 640x448, twice
  the pixels, and its motion draws about 22 frames. That is most of the opening.
- Rust's build, tests and size are those of the whole launcher.
- Earlier rounds, on a busier machine, were closer: C's key took 1.1 to 1.6 ms and
  B's 1.0 to 2.0 ms, and in some B was the cheaper for a key or a step. C opened in
  about half the time or less in all of them. Its memory was 6.7 to 8.0 MB.
- A ran on lavapipe, a GPU made of CPU. Its CPU, memory and opening say nothing
  about a real GPU. That, its power use and its latency cannot be judged here.

Needed to build: C nothing but Blood. B a clang that `pkg/ui` accepts. A also
wgpu-native (nixpkgs has 29.0.1.1, the version the host wants), Vulkan, HarfBuzz,
FreeType, fontconfig, xkbcommon and wayland.

## What stood in the way of pkg/ui

- `ui.WindowHost` and `WaylandHost` are extern services, and Blood refuses a layer
  of ours for them. So B implements `ui.engine.Backend` and `TextSystem` instead.
- The `pkg/ui` of Blood 0.0.20 has no layer shell; the repository's head does.
- As a dependency, the GPU host does not build: Blood compiles other packages' C
  without inline assembly, which `shell_linux.c` uses. A was built as part of a
  workspace, to measure it. That is not a way to ship.

B's gains are real: a third of the app's lines, and layout, text fields and an
accessibility tree for nothing. It is worth another look when these change.

## How a GPU would come in

Behind `scootui`'s drawing, never beside it: the apps say what to draw, the CPU
painter stays the default and the reference for pixels, and a painter on `pkg/gpu`
is a second one, chosen when there is a real GPU and it proves cheaper there. A
key costs under a millisecond on the CPU, so the panels gain little. The
compositor, which moves whole windows, gains most and should come first.

## Blood's packages instead of our own code

A program that does nothing is 133 KB and builds in about 1 s.

| Package | Cost | Verdict |
|---|---|---|
| `image` | in use | keep: PNG and JPEG |
| `toml` | in use | keep |
| `svg` | +328 KB, builds in 7 s, 9 to 12 µs for a 24 px icon | use it for the image icons still missing; `scootkit.art` stays for the built-in ones |
| `motion` | +66 KB, 33 ns a pose | use it when springs get options; the table in `scootui.draw.ease` holds Rust's own curve |
| `fuzzy` | +131 KB, 25 to 32 ns a name | not for the launcher: it orders matches otherwise than Rust |
| `color` | no size seen (worked out by the compiler) | not for config: takes `#rrggbb`, not `rrggbbaa` |
| `watch` | not built: brings `walk`, which wants a grant for files, environment and C | no: `scootkit` watches a file in a few lines |
| `time` | not built: wants file access | no: `std` gives the local offset |

## blood/scootlaunch: what is there

Way C needs the core first, and that is done: desktop entries
(`scootkit.desktop`, for others too), `Exec` lines, ranking, history, config, options,
`--list`, `--query`, `--check`, and finding what `--run-id` names.

**Missing:** starting programs (`--run-id` says `launch-failed`), writing the
history, and every panel: launcher, `--dmenu`, `--run`, `--windows`, `--switcher`,
`--looks`. They exit 1 and say so. The Rust launcher stays the one to use.

### Proven

- `bench/launch.py`: random and damaged files, folders, histories, options and
  configs. The last 10,677 runs: same output and exit code as Rust in all, as was
  Rust with itself. The first 17,082 found one difference, in `--help=x`; fixed.
  Error texts of a refused config are not compared.
- `launch.py ... fold`: 2,929 letters with another case, 3,005 searches, none differ.
- 38 tests. Scores are checked against trying every alignment; a warm search
  allocates nothing.
- `bench/launch-plants.py`: 35 bugs planted. At first the tests caught 24, the
  comparison 7 and nothing 4. With tests added, the tests catch all 35.

### Measured (`bench/launch-times.sh`)

| | Blood, the core | Rust, the whole launcher |
|---|---|---|
| Release build from nothing, after an edit | 4.5 s, 1.6 s | 212 to 231 s, 111 to 184 s |
| Tests from nothing, after an edit | 6.1 s, 1.5 s | 306 s, 105 s |
| `--list`, 400 entries | 6.5 ms | 12 ms; 4.3 ms from its cache |
| `--query`, 400 entries | 6.2 ms | 12 ms; 5.7 ms from its cache |
| Peak memory, 1,200 entries as JSON | 4.2 to 4.8 MB | 7.4 to 8.0 MB; 6.6 to 7.0 from its cache |

Rust's cache wins on `--list`. Blood keeps none, and so has none of its bugs.

## What Blood made better

- The allocation budget found that each key copied the typed text.
- No cache, no lock, no thread: reading everything is fast enough.
- One table drives the options; one `match` covers the commands.
- Edits build and test in seconds.

## Still shaped like Rust

The scoring rules, limits and wording, since they can be seen from outside.

## Bugs found in Rust

Seen happening:

1. `--list --lenient` after `--list` leaves out what only the lenient reading takes:
   the cache does not know the option.
2. A program installed after its entry was cached stays hidden (`TryExec`).
3. An argument that is not UTF-8 aborts with a core dump.

From reading the code only:

4. In a list, `a\\;b` (an escaped backslash, then the end of an item) is read as
   an escaped semicolon. Blood does the same, on purpose.
5. An empty `XDG_CONFIG_HOME` gives a path relative to the current folder.
6. Two launchers at once can lose a count in the history.
