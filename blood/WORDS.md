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
| `scoot msg`'s kin in the bar, with Rust's refusals | `scootbar/msg.blood` |
| `scoot record`: a program beside the compositor, never a part of it | `scoot/record/` |

## What is proven, and how

| Check | Script in `bench/` | Result |
|---|---|---|
| 320,000 damaged and whole messages, Rust and Blood | `ctl/same.sh` | 0 differ |
| 400,000 messages, the readers written by hand and the derived ones | `ctl/same.sh` | the same bytes |
| 20,000 command lines of `scootbar` | `bar-words.pl` | 0 differ |
| 16 sets of files, flags and reloads, 32 pictures each | `bar-flags.pl` | @FLAGS@ |
| 167 texts of `scoot` | `scoot-texts.sh` | 0 differ |
| 3,000 command lines of `scootctl` | `ctl/cli.pl` | 0 differ |
| Recordings under a Rust and a Blood compositor | `record.pl` | @REC@ |
| Planted bugs: recorder and bar | `words-bugs.txt` | @PW@ |
| Planted bugs: messages and `scootctl` | `ctl/planted.txt` | @PC@ |

Left out of the comparison of command lines: the version, the wording after "the value is not
JSON:", the wording for a bad config file, "(os error N)", and notes on stderr when all went well.

## Measured

Medians, on a machine shared with other work (load 8 to 24).

| Messages | By hand | Derived | Rust |
|---|---|---|---|
| Lines of code | 1,576 | 361 | |
| 200,000 messages, processor time, median of 9 | 0.230 s | 0.220 s | 0.260 s |
| Test program | 593 kB | 790 kB | |
| Release build from nothing, processor time, median of 3 | 13.8 s | 20.5 s | |
| Release build after an edit, wall | 0.7 s | 0.8 s | |
| Dev build from nothing / after an edit, wall | 10.0 / 0.8 s | 10.2 / 0.7 s | |

So the description costs 197 kB and a third more of a clean release build.

@RECTABLE@

@BARTABLE@

## What Blood made better

- One row in a table is a flag, its key, its help and its JSON. In Rust they are four places.
- A field of a message is named once. Rust's serde does as much; the hand-written Blood did not.
- The recorder waits for its reader with a limit, so a stop ends a recording whose reader hangs.

## What Blood made different

- `scootbar daemon --check` does not start the modules, so it lacks their "note:" lines.
- Errors in JSON name the byte, not serde's line and column. The bar's file errors lack "(os error N)".
- Command lines that are not UTF-8 are refused; Rust panics.
- Fonts are looked for in fewer places than in Rust.

## Still shaped like Rust, or missing

- Shape 7 (`scoot look`'s words) and shape 15 (one table of the bar's modules) wait for `wear`,
  which rewrites those files. `scootbar/flags.blood` holds the order of the modules until then.
- At that merge: `amend()` must call `scootbar.config.over`, and `.Looks` goes into `LISTED`.
- Two pages of grammar in `scoot msg`'s help are text; a test holds them to the description.

## A fault in Blood 0.0.22

The cache of machine code in `~/.cache/blood`, which all workspaces of a user share, takes
`g(A, B)` for `g(B, A)`, and `[A, B]` for `[B, A]`, when A and B are constants of one type.
Whichever was compiled first is used for both. Changed values and plain numbers are told apart.
@CACHE@
Seen because a planted bug was "missed" and the sources without it then failed.
`bench/ctl/planted.pl` now gives each bug a HOME of its own. The other scripts that plant bugs
do not, so what they call missed may have been caught. Until it is mended, build what is to be
shipped with an empty HOME.

## Found in Rust, not changed

- `scoot record`: stamps from another clock could make it repeat a picture without end (read, not run).
- `scoot record` missed pictures in motion here: 42 of 60 a second reached the film.
- `scootbar msg invoke` without a module complains about `scootbar msg set`.
- A flag given twice to `msg` refers to `scootbar daemon --help`; `--version x` suggests
  `scootbar --version --help`.
- The main help page has two examples that are not indented.
- `scootctl` panics on words that are not UTF-8.
