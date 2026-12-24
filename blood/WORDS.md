# What the programs say and take

The messages between the compositor and its tools, the flags and help of the bar, and
`scoot record`. Rows B9, B10 and C12 of `GAPS.md`, and its shapes 2 and 8. Compared on vm2
with the Rust sources of the same day.

## What is there

| Part | Where |
|---|---|
| One description of every request, answer, event and action. Reading, writing and refusals are derived from it | `scoot-ipc/derive.blood`, `scoot-ipc/json.blood` |
| Help of the 25 requests and 37 actions, from the same description | `scootctl/help.blood` |
| The bar's settings, one row each: flag, key in `bar.toml`, value, default, help | `scootbar/flags.blood` |
| Flags laid over the file, also after every reload | `scootbar/config_flags.blood` |
| `help daemon`, `help msg`, `--help --json` | `scootbar/help.blood`, `scootbar/help_pages.blood` |
| `scootbar msg` in the bar, with Rust's refusals | `scootbar/msg.blood` |
| `scoot record`: a program beside the compositor, never a part of it | `scoot/record/` |

## What is proven, and how

| Check | Script in `bench/` | Result |
|---|---|---|
| 320,000 damaged and whole messages, Rust and Blood | `ctl/same.sh` | 0 differ |
| 400,000 messages, the readers written by hand and the derived ones | `ctl/same.sh` | the same bytes |
| 35,000 command lines of `scootbar` | `bar-words.pl` | 0 differ |
| 16 sets of files, flags and reloads, 32 pictures each | `bar-flags.pl` | 0 differ; Rust to itself 0 |
| 167 texts of `scoot` | `scoot-texts.sh` | 0 differ |
| 3,000 command lines of `scootctl` | `ctl/cli.pl` | 0 differ but for three known ways: 158 lines (`CTL.md`) |
| Recordings under a Rust and a Blood compositor | `record.pl` | all checks well under each |
| Planted bugs: recorder and bar | `words-bugs.txt` | 44 of 44 caught: 43 by the tests, the last (a stop while the reader hangs) by `record.pl` |
| Planted bugs: messages and `scootctl` | `ctl/planted.txt` | 75 of 75 caught by the tests |

Left out of the comparison of command lines: the version, the wording after "the value is not
JSON:", the wording for a bad config file, "(os error N)", and notes on stderr when all went well.

## Measured

Medians, on a machine shared with other work: load 8 to 24 for the messages, 2 to 6 for the rest.

| Messages | By hand | Derived | Rust |
|---|---|---|---|
| Lines of code | 1,576 | 361 | |
| 200,000 messages, processor time, median of 9 | 0.230 s | 0.220 s | 0.260 s |
| Test program | 593 kB | 790 kB | |
| Release build from nothing, processor time, median of 3 | 13.8 s | 20.5 s | |
| Release build after an edit, wall | 0.7 s | 0.8 s | |
| Dev build from nothing / after an edit, wall | 10.0 / 0.8 s | 10.2 / 0.7 s | |

So the description costs 197 kB and half again of a clean release build.

| Recording 1920x1080 with something moving, 5 times 4 s | Nobody | Rust's recorder | Blood's |
|---|---|---|---|
| Rust compositor, share of a processor | 4.0 % | 6.4 % | 7.0 % |
| Recorder under it: processor, memory (PSS) | | 34.8 %, 16.9 MB | 17.2 %, 9.3 MB |
| New pictures a second, hitches | | 56.3, 21 | 56.7, 19 |
| Blood compositor, share of a processor | 2.8 % | 9.8 % | 11.8 % |
| Recorder under it: processor, memory (PSS) | | 36.6 %, 17.6 MB | 17.8 %, 8.6 MB |
| New pictures a second, hitches | | 52.8, 39 | 56.0, 24 |

Blood's recorder takes half the processor and memory of Rust's, but costs the compositor 0.6 to 2
points more; under Blood's it takes more pictures, which may be why. Nobody recording costs nothing:
it is a program apart.

| Bar | Before | Now | Rust |
|---|---|---|---|
| Release build from nothing, wall / processor, median of 3 | 10.2 / 35.6 s | 10.4 / 36.4 s | not measured |
| Release build after an edit | 1.2 / 2.3 s | 1.1 / 2.3 s | not measured |
| Tests from nothing | 8.7 / 27.8 s | 8.5 / 27.4 s | not measured |
| Tests after an edit | 2.8 / 7.1 s | 2.6 / 6.8 s | not measured |
| A switch of workspace, processor time, median of 5 | 0.150 ms | 0.155 ms | 0.199 ms |
| Memory (PSS) | 2.5 MB | 2.6 MB | 4.5 MB |
| Program | 2,101 kB | 2,166 kB (2,232 kB with the search for fonts, merged since) | 3,085 kB |

## What Blood made better

- One row in a table is a flag, its key, its help and its JSON. In Rust they are four places.
- A field of a message is named once. Rust's serde does as much; the hand-written Blood did not.
- The recorder waits a second for a reader that hangs, as Rust's does, but without a timer signal.
- A recording that ends because the disk is full says so and fails; Rust's ends as if all were well.

## What Blood made different

- `scootbar daemon --check` does not start the modules, so it lacks their "note:" lines.
- Errors in JSON name the byte, not serde's line and column. The bar's file errors lack "(os error N)".
- Command lines that are not UTF-8 are refused; Rust panics.

## Still shaped like Rust, or missing

- Shape 7 (`scoot look`'s words) and shape 15 (one table of the bar's modules) wait for `wear`,
  which rewrites those files. `scootbar/flags.blood` holds the order of the modules until then.
- At that merge: `amend()` must call `scootbar.config.over`, and `.Looks` goes into `LISTED`.
- Two pages of grammar in `scoot msg`'s help are text; a test holds them to the description.

## A fault in Blood 0.0.22

The cache of machine code in `~/.cache/blood`, which all workspaces of a user share, takes
`g(A, B)` for `g(B, A)`, and `[A, B]` for `[B, A]`, when A and B are constants of one type.
Whichever was compiled first is used for both. Changed values and plain numbers are told apart.
`bench/cache-order.sh` shows it in ten lines, in release and in dev builds: `g(B, A)` prints 4, not 23.
Seen because a planted bug was "missed" and the sources without it then failed.
`bench/ctl/planted.pl` now gives each bug a HOME of its own. Of the other
scripts that plant bugs only `launch-plants.py` names a HOME, so what they call missed may have been caught. Until it is mended, build what is to be
shipped with an empty HOME. CI starts with none of that cache but `pkgs`.

## Found in Rust, not changed

- `scoot record`: stamps from another clock could make it repeat a picture without end (read, not run).
- `scoot record` loses more pictures than Blood's on a busy machine: 42 against 55 a second at load 14 to 21.
- `scootbar msg invoke` without a module complains about `scootbar msg set`.
- A flag given twice to `msg` refers to `scootbar daemon --help`; `--version x` suggests
  `scootbar --version --help`.
- The main help page has two examples that are not indented.
- `scootctl` panics on words that are not UTF-8.
