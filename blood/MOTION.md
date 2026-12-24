# Motion, looks and the smaller protocols of the compositor

`blood/scoot` slides and fades windows, wears looks, and speaks ten more protocols.
All of it is off or invisible until settings, a look or a client ask for it, as in Rust.

    blood build scoot.main --release -o /tmp/scoot
    /tmp/scoot --headless -- foot
    /tmp/scoot look apply NAME         # one binary: the compositor, msg and look

| Files in `scoot/` | What | I/O |
| --- | --- | --- |
| `motion`, `travel` | how far each window is from its place; the world told of it | none |
| `corner`, `shade`, `trim`, `art` | round corners, shadows, glows, frames, app colors; the small pictures they are put together from | none |
| `wash` | frame colors on their way from one look to the next | none |
| `worn` | reads a look's layer, and lays it under the user's config | none |
| `change`, `dress` | `looks` and `look_apply`; the state a look is kept in | files, a child |
| `present`, `flat`, `token`, `veil`, `tether`, `gamma`, `heads`, `dialog` | presentation, one-pixel buffers, activation, alpha and content type, relative and held pointers, gamma, output management, dialogs | none, but for a gamma table |
| `haul` | moving and resizing floating windows, by Super or by their own frame | none |

2,360 lines, and 1,230 of tests.

## What is proven, and how

- **Pixels** (`bench/frames.sh`, with `FRESH=1`): 160 of 160 pictures of rounded,
  shadowed, glowing and tinted windows at several scales are the same as Rust's, and
  Rust's are the same as its own. With the GPU renderer (a software GPU) in Blood: 160
  of 160 too. Without `FRESH`, 9 differ: Rust's bug 1.
- **The older run** (`bench/compositor-compare.sh`): 35 of 35 pictures and 66 of 66
  answers, with no settings and with `compositor-look.toml`.
- **The whole desktop** (`bench/desktop.sh`, with `FONT` named: without it the bar finds no
  font yet and ends, which the script used to pass over): Blood's bar, wallpaper and launcher and two
  `foot`s live together in Blood's compositor. All 5 pictures are the same as when they
  run in Rust's, and no log has a complaint before the end. The wallpaper that once
  "was not configured" shows: a sync was answered too early.
- **What clients hear** (`bench/compositor-talk.py`): every scene the same, but for the
  differences it names, and `hotplug`, which the Rust release build cannot play.
- **Looks over the control socket** (`bench/compositor-looks.py`): 83 answers, the same
  but for 4 known (below). Rust against itself: none.
- **Curves and masks**: sums over the Rust source's own numbers
  (`bench/motion-curves.sh`, `bench/corner-curves.sh`).
- **Damage**: 3,000 broken look layers, 20,000 broken configs, and random clients that
  send every request, polite, careless and hostile.
- **No memory** for a warm frame of a slide, of a color fade, or for a held pointer that
  moves (`@budget`). **No wakeups at rest.**
- **Planted bugs** (`BUGS=motion-bugs.txt bench/compositor-plant.sh DIR`, full paths): 34.
  **At first 13 went unnoticed.** Ten new tests and two longer ones close them; then
  each of the 13 was noticed.
- 306 tests pass, with those for the screens (`SEAT.md`).

**Not proven:** a color fade halfway is tested alone, not against Rust. Super-drag could
not be compared, as Rust's control socket cannot hold a modifier. Nothing here ran on a
real screen or a real GPU.

## What it costs

Medians of 5 rounds in turn, load 2 to 12 (`bench/motion-cpu.sh`); three windows, 1280 x 800,
200 ms slides, corners, shadow and glow:

| | Rust | Blood |
| --- | --- | --- |
| 40 focus changes that scroll: CPU | 477 ms | 380 ms |
| 20 workspace changes: CPU | 244 ms | 179 ms |
| 10 looks, colors fading 1 s: CPU | 1215 ms | 634 ms |
| The same three, per wakeup (2 rounds) | 1.4-1.5, 1.3, 1.9-2.2 ms | 1.1, 1.0-1.2, 1.1 ms |
| 5 s of rest | 0 | 0 |
| Memory (PSS) after it | 15.0-17.3 MB | 14.5 MB |
| The older 35 steps: CPU ticks of 10 ms | 79 | 38 |

A wakeup is not quite a frame: Blood woke about a tenth less often, and frames were not
counted.

| Blood builds (load 5 to 8, `bench/compositor-build.sh`) | Time |
| --- | --- |
| Release from an empty store; after an edit | 13.9 s; 3.0-4.0 s |
| Dev; after an edit | 15.1 s, with release already built; 3.4-3.5 s |
| All tests from there; after an edit | 29 s; 6.1-8.9 s |

**Rust's build and tests were not timed**: they do not fit in the 500 MB of disk this
work was allowed. So "builds faster than Rust" is not shown here.

## What Blood made better

- A window that is resized is told the next size when it has taken the last one, so a
  slow client is not flooded.
- Time comes in as a number, so a test plays a whole slide or fade without waiting, and
  any order of layout changes is tried against "no window jumps, all come to rest".
- It ends with 0 on SIGTERM and leaves no socket, lock or look folder (Rust: bug 4).
- The client under the pointer hears at once when what was above it goes; Rust tells it
  at the next motion.

## Still shaped like Rust, or missing

- **`linux_dmabuf` is not there**: clients that draw with a GPU need it.
- **The compositor does not start the wallpaper daemon** or hand it a look's
  `[wallpaper]`. It checks the section and uses its fade; `look_apply` does not list
  "wallpaper" as Rust does.
- Output management can be read, not changed: every plan fails, as in Rust.
- XWayland was not part of this.
- What decoration mode a window has after it hides and shows again was not compared.

## Found on the Rust side

None is fixed there. 2 and 5 are from reading only.

1. After a change of colors (`recolor_strips`) frames with continuous corners use another
   outer mask than when built: up to 95 levels off, until rebuilt.
2. A new window's fade is timed from when its toplevel is made, not from when it shows,
   so a slow client's window skips it.
3. A pointer lock lasts after the user leaves the workspace: the pointer stays held by a
   window nobody sees.
4. A headless scoot does not handle SIGTERM: its private look folder, socket and lock stay.
5. `look_apply` reads what the child printed only after it has ended: more than a pipe
   holds (64 KB) would block both until the 120 s limit.
