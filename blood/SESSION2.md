# The session and its settings, second part

One table for the settings, the wallpaper, SIGHUP, what programs are told of the
desktop, and the log. The first part is `SESSION.md`. All of it ran headless, beside
the Rust scoot, on a VM with 12 cores.

| Files in `scoot/` | What | I/O |
| --- | --- | --- |
| `settings`, `settings_table` | every key once: kind, limits, default, help, when it counts | none |
| `help` | the flags; `--help`, `--version` and `--print-default-config` come from it and the table | none |
| `options`, `reload` | a file read by the table; what a reload changed, kept or refused | the file |
| `wallpaper` | the `[wallpaper]` section, over the look's, as a job for `scootbg` | none |
| `handover`, `paper` | when `scootbg` is started and who hears of it; the rim that does it | none; processes |
| `change` | a change of look: who waits, how long, and the way back | a pure core and its rim |
| `signal`, `session`, `log` | SIGHUP; the `XDG_` words for children; `RUST_LOG` | little |

## A new setting

Add a word to `Key`, a row to `settings_table` and an arm to `Options.put`. The compiler
asks for the arm. The file, the clamps, the notes, the reload's words, the help and
the default config come from the row.

`[gestures]` and `[xwayland]` moved this way while their branches were merged: each
`when: .Missing` became `.Now` or `.Start { because: … }`, each key got its arm, and
`take_options` calls `r.section(was, mut o, "gestures")`. Their own parsing, limits and
reload lines are gone. `[virtual_input]` is the last section that is `.Missing` and
goes the same way. A flag that stands for a key: `settings.switch_on(.Xwayland)`.

## What is proven, and how

- **Settings against Rust** (`bench/compositor-config.pl`): 187 files, 58 of them on the
  wallpaper and looks, and 297 damaged ones. What is taken, refused, reported and handed to
  `scootbg`: 0 differ. Rust against itself: 0.
- **Printed texts** (`bench/scoot-texts.sh`): 164 of help, default config and mistakes, the
  same byte for byte.
- **A session** (`bench/session-live.sh`): what children are told, the wallpaper at the start,
  a reload that waits, a `scootbg` that fails, two looks and back, six values of
  `RUST_LOG`: the same.
- **SIGHUP** (`bench/hangup.sh`): the same 5 checks pass in both.
- **`handover` and `change`** are walked by `pkg/verify` through every order of
  requests, ends, failures, callers and time, within small limits (3 sections, 2 callers).
  Everybody is answered once, nothing is left that nothing wakes, and at rest the newest
  wallpaper is the one shown.
- **Planted bugs** (`bench/session2-bugs.txt`): 32. 27 were noticed at first, all 32 after five
  new tests. This ran before X11 support was merged, and was not repeated after it.
- **Tests**: 350 of 350 in `scoot` after the last merge.

Not run: pictures against Rust (nothing here draws), and the real `scootbg` (a stand-in
wrote down what it was given).

## What it costs

Medians of 3, load 12 to 17 from other work. Rust does things this one does not yet.

| | Rust | Blood |
| --- | --- | --- |
| Release build from nothing | 132 s (measured earlier) | 8.4 s (once) |
| Release build after an edit | about 91 s (measured earlier) | 2.3 s |
| `blood check` after an edit | | 0.3 s |
| Tests after an edit, built and run | not measured | 4.7 s |
| Tests from nothing | not measured | 19.6 s (once) |
| Start, processor time | 17.7 ms | 5.7 ms |
| 300 lines in foot | 175 ms | 78 ms |
| 100 pointer moves | 20.1 ms | 13.6 ms |
| 50 questions | 9.8 ms | 6.4 ms |
| 20 screenshots | 122 ms | 62 ms |
| 40 changes of scale | 659 ms | 174 ms |
| Memory (PSS) | 21.2 MB | 11.0 MB |
| Program file | 11.4 MB | 4.8 MB |

The build folder is 606 MB after a release build and the tests. **Where Blood does not
win**: the program file doubled since `SESSION.md` (2.2 MB) and memory grew by 2 MB, from
all that was merged since.

## What Blood made better

- **One description of a setting.** Rust has the struct, the parser, the reload's comparison
  and the printed default apart, and tests that hold them together.
- **The waiting is decided in one place without I/O**, so its orders could be walked.
- **A caller never waits for nothing.** In Rust, a waiting reload behind a handover that is
  still running, whose own start then fails, seems to sit out its 30 s (from reading, not run).

## What Blood made different

- A connection stays open after `reload --wait-wallpaper`; Rust closes it.
- The log is `scoot: TEXT` on stderr, not tracing's lines on stdout. `RUST_LOG` chooses
  the same levels.
- The keys in a reload's answer may come in another order.
- A look's picture is checked by asking `scootbg check-image`; Rust does it itself.

## Still shaped like Rust, or missing

- `tty`, `screen` and `xserver` write to stderr past `log`, so `RUST_LOG=off` does not
  silence them. Their one `eprintln` each way becomes `scoot.log.warn`.
- `[virtual_input]` has no effect yet, and the log and a reload say so.
- `Options` still holds a field for each value beside the table's own list.
- `scoot record` is not here.

## Found on the Rust side

Not fixed. 1 and 3 were seen running, 2 is from reading:

1. A waiting reload ends its connection, so a script cannot send a second request on it.
2. The wait behind a handover that then cannot start (above).
3. With `--xwayland` and nothing in the file, every reload says that `xwayland.enabled`
   takes effect on restart, though nothing changed. Copied here.
