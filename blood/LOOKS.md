# Looks in Blood

What `BG.md` left open: the rest of `scoot-look`, `scootctl look`, one way for
apps to follow a look, and cheaper wallpaper transitions. The Rust crates are
untouched.

## What is there

| Where | What |
|---|---|
| `scoot-look` | reading, checking and rendering looks (`BG.md`); the state folder with its record and link; the catalog; base16 import; a look from a picture; fades between colors; shadows; sunrise and sunset; what an app reads (`layer`, `follower`); the rows of the bar's `looks` module (`picker`) |
| `scootctl/looks` | `look list current show validate build wiring apply next prev random sync toolkit new save export auto pick preview`, and the two hidden commands their timers run |
| `scootkit/mix.blood` | mixing two rows of pixels, for any app that fades |

## How an app follows a look

`scootctl look` renders the look into a folder, points the link `look` in the
state folder at it, then asks the compositor and each bar to read it again, and
tells the notifications. The launcher, the lock and the login screen read it
when they start (the login screen from `look/greet.toml` beside its config, so its
state folder is `/etc/scoot`; the lock from the same file in the user's). What each is asked, on its own socket:

| App | Request | Answer |
|---|---|---|
| bar | `{"easing":"ease-out","fade-ms":300,"protocol":1,"type":"reload-look"}`; without the first two it changes at once | `{"type":"ok","scope":"look"}` or `{"type":"error","message":...}` |
| notifications | `{"protocol":3,"type":"reload","scope":"look"}` | the same |

`scoot_look.Follower` holds an app's colors and does the rest. The app names its
colors, the ground first, with what they are without a look (the user's own
config laid over the built-in ones):

    let state = scoot_look.state_folder(.None) ?? ""
    let f = scoot_look.Follower.new(.Bar, state, ["colors.background", "colors.foreground"], [ground, ink])

    // At the start, and on each request:
    match f.follow({ key => user_has(key) }) {
        .Stands { why } => answer_error(why)          // go on as before
        .Taken { rest, notes } => use_settings(rest)  // fonts, sizes and so on
    }

    // At the start, and for a request without a fade: the new colors at once.
    let _ = f.step(1.0)
    // Else on every frame, until `f.moving()` is false:
    if f.step(fade.at(now - began)) { draw(f.colors()) }

`fade` is `scootkit.ease.Fade`, made from the request's two keys. The reader is
`.Bar`, `.Notifications`, `.Launcher` or `.Login` (the lock's, too). The lock has
read it with `scootui/draw/look.blood` until now, which could stand on this.
The rules are Rust's: the user's own keys win; the bar takes a file whole or
not at all, the others leave out what is wrong; a missing or broken look
changes nothing in a running app; text never fades through its ground's color.
A look that comes in the middle of a fade starts from the colors of that moment.
`step` does not allocate. No app uses it yet: the bar is another agent's.

For the bar's `looks` module: `worn(state)` and `worn_text` for the label,
`Picker.rows` for a page of the popup, `Picker.command(row, scoot)` for what a
press runs, `Picker.json` for the bar's query.

## What is proven, and how

| Check | Result |
|---|---|
| `look-ctl.pl`: every command in worlds that start the same, with helpers, compositor and bars played by the script; output, exit code, what was asked of whom, every file and its mode | 364 cases, 1754 steps: 363 cases the same in the last whole run; the one message that differed is fixed and its case run again |
| The same, Rust against itself | 363 of 364 the same; a preview that ends after one second may or may not have ended |
| `look.sh`, seed 1 | 1233 same |
| `look-parts.pl`: sun, colors, fades, state, catalog; 3 seeds | same, but for 2 of 18,000 damaged records: of two unknown keys the other is named |
| `look-make.pl`: looks from random schemes and pictures, seeds 22 to 24 | 4500 same, after a scheme called "İstanbul" had shown a bug in Blood |
| `bg-cli.pl`, seeds 1 and 7 | 5492 command lines same |
| `bg-daemon.sh`, 8 step files | 330 screenshots: 315 same, 7 off by 1 to 3 levels in a few pixels, 8 after `--shuffle`, where Rust differs from itself too |
| `bg-any.pl`, 3 random runs | 274 screenshots: 272 same, 2 taken before the other output was drawn (a known difference, `BG.md`) |
| `bg-pictures.sh` | 302 same, 104 JPEG within 4 levels, 14 damaged JPEG judged otherwise |
| `bg-ways.sh`, 1500 random transitions | 6000 frames same |
| Tests | scoot-look 59, scootctl 49, scootbg 51, scootkit 67, scoot-ipc 27 |

- **Every answer to a change** is walked in `swap_tests`: 1800 worlds of what the
  compositor and two bars may say, with and without a look before, on trial or
  not, and again on the way back. Either all wear the new look, or all are back
  and whoever is not is named.
- **The power may go** at every step of a change, of a new look and of a record
  (a simulated disk): what is found is the old or the new, whole.
- **Planted bugs**: 68, of which 67 are caught. 6 of the first 58 got away and
  led to tests, two of them because the bug changed nothing (replaced by others).
  The one left, in `shift.blood`, takes a shortcut away that gives the same colors.

Not tested: a real session, a real systemd, a real dconf, mako, helix or btop
(all played by the script), a real bar that fades, real hardware.

## Measured

VM shared with others, load 2 to 6. Commands are medians of 41 runs in turns.
"Edit" is a constant in a file of the looks. The Rust side of the builds is the
crate `scootctl` with what it needs, without linking a program.

| | Rust | Blood |
|---|---|---|
| `look current` | 6.6 ms | 2.0 ms |
| `look list` | 6.1 ms | 2.1 ms |
| `look validate` | 606 ms (69 of processor) | 27 ms (17) |
| `look apply`, rendered before | 1564 ms (79) | 80 ms (49) |
| `look apply`, fresh | 1617 ms (113) | 139 ms (79) |
| Release build, clean | 47 s (110 of processor) | 31 s (82) |
| Release build after an edit | 26-28 s | 5.3-5.9 s |
| Tests, clean | 85 s (156) | 12 s (28), after the release build |
| Tests after an edit | 17.5 s | 4.2-4.3 s |
| Frames shown in a 2 s transition (traced) | 48-50 | 113-119 |
| Processor for an 8 s fade, kernel included | 510-590 ms | 490-530 ms |
| ... and an 8 s wipe | 340-380 ms | 690-800 ms |
| Processor for a 2 s fade | 110-180 ms | 160-250 ms |
| The drawing code alone, a frame (`bg-ways.sh`): fade | 11.6 ms | 0.9 ms |
| ... wipe, bloom, curtain, dawn | 0.8, 2.0, 1.2, 2.9 ms | 0.5, 1.0, 0.9, 1.3 ms |
| Large PNG shown (best of 6; processor) | 99-101 ms; 100-102 | 85-91 ms; 92-100 |
| Memory (PSS), nothing shown | 1.92-1.96 MiB | 2.02-2.07 MiB |
| Memory (PSS) in a transition | 22.8-23.4 MiB | 25.4-25.8 MiB |

Blood shows about 58 frames a second, Rust 25 to 30. So in the running daemon a
frame of a fade costs about half of Rust's, and one of a wipe about the same.
(Rust's daemon plays a fade faster than its drawing code alone suggests, so
that row does not show what a user pays.) Whole rows are now mixed at once and
written straight into the shared memory, where each frame used to be mixed in
the child's own and copied.

**Where Blood does not win:** processor for a whole wipe or a short fade (more
frames; at Rust's rate it would be level or ahead),
memory with nothing shown (0.1 MiB) and in a transition (2.5 MiB: more
of its shared memory is in use, 24.3 against 20.3 MB), and the size of
`scootctl`, 2.95 MB, which does not compare: Rust's is inside the compositor.

## What Blood made better

- `look apply` waits for nothing but its helpers. Rust sleeps 50 ms at a time
  while each one runs, so a change of look takes one and a half seconds.
- What a disk or a crash may leave is part of the tests, not a comment. New and
  saved looks are synced and appear whole; Rust writes them without a sync.
- All that may answer is an enum (`Took`, `Nobody`, `Refused`, `Unsure`), so
  the way back is one function and every combination is run.
- The tests of a change use a disk in memory and helpers behind one service.
- The units of `look auto` are one plan, read back from what it writes and tested
  as that: 720 lines for Rust's 2140, comments included.

## Still shaped like Rust or missing

- **Missing commands**: `look watch`, `look install`, `look target add`,
  `look preview --capture`. They say so and exit 1. Without `install`, a look
  whose wallpaper is a URL can be worn only if Rust's scoot has fetched it.
- The words of all messages are Rust's, oddities included, and so are the names
  of rendered folders, so that both programs can share a cache.
- The command line is still checked in one place (`look.blood`) and read again
  in another (`looks/ask.blood`).
- Two differences kept: `look toolkit on` before any look says that there is
  none (Rust complains about a lock); a sync renders afresh where a ready-made
  render is refused (Rust fails).

## Bugs found in Rust

1. `look/bounded.rs` sleeps 50 ms between looks at a helper: `apply` with
   some twenty short helpers takes 1.6 s, 0.08 s of it work.
2. base16 import refuses a single-quoted YAML name with a doubled quote.
3. `look toolkit on` without a state folder reports a lock that cannot be taken.
4. `look sync` fails outright when the bar refuses the ready-made render.
5. Variants the bar or foot refused stay in the render cache.
6. Scratch folders are cleared by process id, also those of a live process in
   another process namespace that shares `/tmp`.
7. `look save` ignores `[wallpaper]` when there is no `[appearance]`.
8. A failed `look save` leaves its folder behind; saved and new looks are not
   synced; `look new` leaves an empty `.user-looks-staging`.
9. `look export` leaves hard-linked files out without a word (Blood packs them).
10. `fc-match` is asked twice for the same family.

## To repeat

In `blood/bench` on the VM; RUST is a release `scoot`, BLOOD the built `scootctl`:

    perl look-ctl.pl RUST BLOOD ../../looks [--only TEXT] [--part 0/4] [--control]
    perl look-parts.pl PROBE_RUST PROBE LOOKS WORK 1500 21
    perl look-make.pl SCOOT_LOOK_RUST SCOOT_LOOK WORK 1500 22
    perl look-plants.pl COPY_OF_BLOOD WORK [NUMBERS]
    perl look-cost.pl RUST BLOOD LOOKS 41
    bash fade-perf.sh SCOOT SCOOTBG PICTURES fade 2
