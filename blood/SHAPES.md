# Shapes 3, 4, 7, 11, 12, 13 and 15

The rows of "Still shaped like Rust" in `GAPS.md` that are no screen or GPU code.
Nobody should notice from outside, but for the faults named below, which are fixed.

## What is there

| Shape | Where | What |
|---|---|---|
| 3 | `scoot/request` | `act` is a table: a row for each kind of object reads its request and hands it to that protocol's function, which stands beside what the protocol keeps. 416 lines became 130 |
| 3 | `scoot/tokens` | who may come to the front, a part that knows no `World`, with private fields and a model |
| 4 | `scoot/args`, `scoot/help` | the help's table of options is also what reads them; each says what it `sets` |
| 4 | `scootbg/flags` | one enum of flags and one reader for `daemon`, `set`, `clear` and `apply-config` |
| 4 | `scoot-greet/cli` | each command's flags are an enum read by its names; one step takes flag and value |
| 7 | `scootctl/look`, `look_auto`, `looks/ask` | a look command is read once, into an enum with what it needs; `looks/run` is one match over it |
| 11 | `scootbar/pulse` | a wish for the level or the mute is `Nothing`, `Waiting` or `Sent`, with its device and value |
| 12 | `scoot/window` | who draws a window's frame is `Unsettled`, `Client` or `Compositor`, not 0, 1 or 2 |
| 13 | `scootctl` | 4 functions take the whole `Host`, where 50 did: those that hand out layers |
| 15 | `scootbar/module` | a module's row comes from its place in the enum; `Each<T>` is the one table by module |

## One home for what was there twice

| What | Now in | Was in |
|---|---|---|
| The line a password is typed in, the checker's end of the talk, whose account it is, a message made fit | `scoot-secret`: no fonts, pictures, files or TOML | `scootui/line`, `scootlock/judge`, `system`, `words` |
| What the lock and the login screen put on an output | `scootui/cover` | `scootlock/lock`, `scoot-greet/present` |
| `suggest`; `minutes`, for HH:MM; lines out of a stream; Oklab to light; the spring and easing out | `scoot-common`: pure functions, so a user grants no C calls | 2, 4, 2, 3 and 4 places |
| `escaped` | `scootkit/words` | also `scootlock/cli`, `scootnotify/config` |
| Dialing the compositor; the machine's id; `print` | `scootkit/wire.dial`, `base` | 3, 2 and 2 places |
| The curves of a wallpaper | `scootkit/ease` | also `scootbg/easing` |

- `scootpam` and `scootlock-check` are built from `scootkit`, `scoot-secret` and `scoot-common`. An edit of
  `scootui` or `scootlock` no longer reaches the program that sees the password. It is as large as before:
  the linker had left the rest out already.
- **A package lists the C functions it declares itself, and no others.** Those of what it is built on come
  with `allow_ffi`. One that declares none but hands out `Libc` says `ffi: Ffi {}`. 13 lists of some 30
  names, each to be kept in step, are gone. `blood check` lets a missing name pass where only C code
  has it; a release build refuses it.
- **A copy had drifted.** The lock and the notifier printed U+202E, which turns text around, and U+200B
  as they came in an error about a wrong word. Rust spells them out, and so did `scootkit`.
- `scootbg` with an empty `WAYLAND_DISPLAY` tried `wayland-0`. It now fails as Rust and the others do.

Alike, and left: `Hears` of the lock and of the login screen are two tables of two screens, with five short
functions in common. The three `wear` each put other settings on another type, in other words.
`Message` (`GAPS.md`).

## Proven

Before is the commit this began from. Rust is `~/rust-now` (eb2856898).

| What | Before | After | Rust against itself |
|---|---|---|---|
| `look-ctl.pl`: look commands run for real | 364 of 364 cases the same | 364 of 364 | |
| `ctl/cli.pl --look`: how a line is read (new) | | 8,000 lines, 0 differ | 1,000, 0 |
| `ctl/cli.pl`: `msg` | 1,500 lines, 0 differ | 1,500, 0 | |
| `bar-words.pl` | 3,000 lines, 0 differ | 3,000, 0 | 1,000, 0 |
| `bg-cli.pl` | 3,246 lines, 0 differ | 3,246, 0 | 1,746, 0 |
| `greet-cli.pl` (new) | 5,494 lines, **434 differ** | 5,494, 0 | 5,494, 0 |
| `scoot-texts.sh` | 167 texts, 0 differ | 167, 0 | |
| `compositor-words.pl` | 147 requests, 1 differs | the same 1 | 0 |

The 1 is the order in which a new subscriber hears its first `columns`; it is not from here.
One whole run of `look-ctl.pl` with the old program had one case differ (`drawn from black`, in a
busy hour); it did not come again in 5 tries, Rust against itself among them.

- **Tests built from nothing**: all 1,528 pass, in the 18 packages touched (`scoot` 471, `scootbar` 302, `scootkit` 95).
- **No wish is lost or sent twice**: the model of shape 11 goes through every order of clicks,
  replies, unplugging and switching. It holds each request against the last click. Four slips in the
  model itself (sent again, forgotten, sent to another device, never ended) must be noticed, by
  `verify.breaks(...).assert_caught()`.
- **A token opens one door once**: the model of shape 3 goes through every order of six steps of two clients,
  a command and the clock, and compares each token with who earned it.
- **Planted bugs**: 49 in the changed files (`shapes-bugs.txt`) and 7 of `ctl/planted.txt` whose code
  moved, one at a time, each with caches of its own: all are caught by a test of that very thing. The first run missed 3 (2, 6 and 18;
  18 was hidden by a test that failed from load) and later 3 more (39, 41 and 43), so six tests are new or longer.

- **The same as Rust still**, with what now has one home: the lock, 75 pictures (`lock-parity.sh`); the login screen, 141
  of 147 (`greet-parity.sh`; in 4 Rust differs from itself, and `logind-back` and `logind-gone` differed before
  too); `notify.sh` 47 of 74 files, as before; its shapes, 2,000 stacks; the switcher, 36 cases;
  the portal, 441 lines of the bus. `lock-faults.sh` passes.

## Measured

Processor seconds, medians of three (the tests of `scoot`: of two, as the disk was full in the third), before
and after in turns, on three cores of their own beside other work (load 6 to 12; the clock swings too
much then to be told). No difference is larger than between rounds.

| Program | Build from nothing | After an edit | Tests from nothing |
|---|---|---|---|
| `scoot` | 87.5 → 97.2 | 3.1 → 2.8 | 71.8 → 63.7 |
| `scootbar` | 45.4 → 43.8 | 2.6 → 2.4 | 34.2 → 33.7 |
| `scootbg` | 47.2 → 41.3 | 2.4 → 2.3 | 17.8 → 18.9 |
| `scootctl` | 68.6 → 66.6 | 3.5 → 3.0 | 23.9 → 23.4 |
| `scoot-greet` | 52.6 → 54.8 | 2.2 → 2.4 | 25.8 → 26.4 |

The five programs are as large as before, to the byte. All the sources: 5 lines fewer, 171 more of tests.

Shape 3 by itself, then what is there once: each against the commit before it.

| | Before | After |
|---|---|---|
| `scoot` built from nothing, both changes, 4 rounds in turns | 78.5 | 74.8 |
| `scoot` after an edit | 3.8 | 3.1 |
| `scoot`'s tests from nothing | 76.4 | 76.4 |
| A request read and obeyed, 3 times 5 rounds in turns (Rust: 158 ns) | 68 ns | 56 ns |
| The programs | | as large to the byte; `scoot` 5,377,360 |

The rounds of a request lie from 45 to 95 ns before and after alike: no slower is all that can be said.
What is there once took 260 lines from the programs and gave the tests 115.

| File | Lines before | After |
|---|---|---|
| `scootbar/module` | 180 | 132 |
| `scootbar/pulse` | 433 | 434 |
| `scootctl/look` | 320 | 388 |
| `scootctl/look_auto` | 108 | 103 |
| `scootctl/looks/ask` | 80 | 67 |
| `scoot/args` | 92 | 88 |
| `scoot/help` | 212 | 217 |
| `scootbg/cli` | 370 | 274 |
| `scootbg/flags` |  | 86 |
| `scoot-greet/cli` | 286 | 307 |
| `scoot/window` | 417 | 422 |

## What Blood made better

- A flag without a line that handles it does not compile: `match` over the enum has no `_`.
- `@derive(std.FromName)` with a name for each variant is the whole table of a command's flags.
- `fail Helped { page }`: help ends the reading from any depth without being a fault.
- `verify.breaks` keeps the model honest inside the tests, with no patch and no rebuild.
- `blood check --all-errors` and the lint `unused_needs` list what a function may really touch.

## What Blood made different

- A type's array length must be a literal, so `Each<T>` says 46 and a test holds it to `COUNT`.
- `Option<fn(str) -> T>` cannot say that its result is owned: scootbg's reader is told by an
  enum instead what the one plain word is.
- A timeout too long for the clock is waited for (Rust panics, below).

## `scoot` stays one package

The one clean line is the wire with its protocols: `wire` and `protocol/`, 5,900 lines, know nothing of the rest. Tried
as a package of its own in a copy (2 files moved, no name changed, all 471 tests pass), then one line added to
`scoot/clip` or `scoot/shortcut`. Processor seconds, medians of 5 or 6 rounds in turns, the clock in brackets:

| After that edit | One package | Two |
|---|---|---|
| `blood check`, `clip` | 3.1 (8.4) | 27.1 (12.9) |
| `blood check`, `shortcut` | 3.3 (8.6) | 22.4 (9.6) |
| `blood test` after it, `clip` | 33.8 (23.5) | 29.9 (20.6) |
| `blood test` after it, `shortcut` | 34.5 (20.1) | 32.4 (14.6) |

Both steps together cost 37 in one package and 55 to 57 in two: not worth it. What an edit waits for is tests that run
each time, 347 of 471, whatever was edited. Added up, four of `feed` run for 21 s and one of `grip`
for 5, on a busy machine.

## Still shaped like Rust or missing

- Other parts of `World` (3): what waits for the GPU, gamma tables, virtual devices and tablets are lists
  that one file writes and the server empties. Their rules need the clients, so a type around each would
  give a name and rule nothing out. Functions that take all of `World` to change are not fewer than before.
- `scootnotify` and `scootlock` (4): few flags, each with wording of its own, and a flag without a
  handler is already refused as unknown. A shared reader would add lines and prevent nothing.
- `cli.Command` (4) is still used nowhere: it words help and mistakes its own way.
- `scoot-greet/cli` is 21 lines longer. It bought what the first point above says.
- `fullscreen`, `maximized`, `floating` and `visible` (12): copies of the layout's answer, written in one
  place at each arrangement, and any of them can be true together. `decided` and `owed` are not the layout's.

## Bugs found

In Blood's scoot, all from before and fixed here:

1. `scootgreet` took words that are not UTF-8, with the broken part replaced. Rust refuses them.
2. `scootgreet --answers-fd +5` was refused; Rust reads 5.
3. `scoot look --state= ...` and `--socket=` used the empty path; Rust takes them as not given.
4. `scoot look preview --capture --timeout 18446744073709551615` ended in a trap.
5. The tests did not notice a click that counts from another device's wish, or a second mute that
   forgets the first. They do now.

In Rust, not fixed: 4 as well. It panics (exit 134, `crates/scootctl/src/look/preview.rs:354`), and the
hidden compositor it had started runs on for good.

## To repeat

`CTL.md` has `cli.pl`. In `blood/bench`:

    perl greet-cli.pl [--seed N] RUST_SCOOTGREET BLOOD_SCOOTGREET
    PLANTED=$PWD/shapes-bugs.txt TESTS=scootctl TEST_SECONDS=60 perl ctl/planted.pl COPY_OF_BLOOD 11 17
    bash shapes-build.sh 3 COPY_BEFORE COPY_AFTER
