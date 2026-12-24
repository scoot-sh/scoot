# The apps, second round

Rows A5 to A9 and shapes 5, 9 and 13 of `GAPS.md`, for scootnotify, scootlock,
scoot-greet, scootlaunch and scootbg.

## What is there

| Where | What |
|---|---|
| `scootkit/ends`, `scootbg/daemon` | which signals end a program: not one it was started to ignore |
| `scootui/fonts` | the one font finder: by option, file, family, then the usual ones; the look's clock font |
| `scootkit/entry` | the one reader of desktop entries |
| `scootkit/claim` | one way for a daemon or a panel to have its display: a pure state machine and its rim |
| `scootkit/blur` | the one blur, in place, for pixels of any size |
| `scootui/draw/frost` | pure: a picture's head, its place under a surface, laying glass |
| `scootui/frost`, `frost_watch` | the wallpaper daemon's pictures: finding, checking, watching, giving back |
| `scootnotify/behind` | what is behind the cards and the center |

## Proven

Against the Rust programs, with Rust against itself as the control.

- `bench/notify-frost-parity.sh`: 12 scenes over a wallpaper (cards, hover, center,
  new and no wallpaper, reduced transparency, other corner) in afterglow and linen at
  scales 1, 1.5 and 2: 72 pictures. 71 are the same to the pixel. In `closed` (linen,
  scale 2) both Rust's second run and Blood differed from Rust's first by the same
  amount; run again, all 12 of linen at scale 2 were the same.
- Login, `bench/greet-parity.sh`: 147 pictures. 142 are the same; three (`badwall-said`,
  `letters-badfile`, `none-closed`) also differ between two Rust runs; two (`logind-back`,
  `logind-gone`) differ by Rust's bug 6 in `GREET-UI.md`.
- Lock, `bench/lock-parity.sh` with the stand-in checker: 85 pictures, all the same. (`slow-asked`
  differed once, as much between two Rust runs, and not when run again.) Words about broken
  pictures and TOML differ.
- `bench/ends.sh`: 24 cases (scootbg, scootbar, scootnotify, scootlaunch), none differ.
  `bench/launch-ends.py`: 40, of which 2 differ in words only.
- Entry reader: 100,000 random and damaged entries, and 8,544 runs of the launcher's
  core: no difference.
- `claim`: every state a model reaches (750 for daemons, 11,194 for panels), 10 slips
  caught, 1,750 random walks on the real kernel agree.
- Frost: each pixel against plain arithmetic; any cut gives the same as the whole; white
  over white stays white for every tint and share; 4,000 damaged indexes; no heap on the
  warm path (`@budget`). Blur: 400 random pictures against the plain definition.
- 26 bugs planted in blur, ends, entry, frost, watch and toasts: 22 caught at first. Two of
  the other four are caught by tests added for them. Two are not caught by any unit test:
  a second stretched row kept where the first is reused, and `reduce` never turned off
  (planted in the program, 4 of 12 scenes showed it).

## Measured

vm2, 12 cores, with others at work: load 7 to 20, so times are rough.

| | Rust | Blood |
|---|---|---|
| scootnotify in a frosted look, PSS before the first card | 1.4 MB | 2.1 MB |
| the same with cards, scale 1 / 2 | 3.3 / 6.7 MB | 3.6 / 3.7 MB |
| the same with the center, scale 1 / 2 | 5.9 / 6.3 MB | 3.9 / 4.0 MB |
| the same 9 s after the last card went | 3.8 to 7.2 MB | 2.3 to 2.4 MB |
| pointer to another card, frosted / flat | 0.92 / 0.71 ms | 0.96 / 0.60 ms |
| a card that comes and goes, frosted / flat | 11.0 / 9.2 ms | 11.8 / 7.9 ms |
| a new wallpaper under cards | **3.2 ms** | 7.9 ms |
| launcher with 2,000 programs until it shows | **7.4 ms** | 14.1 ms (16.1 before) |

PSS is from the parity runs, one per scale. Processor times are medians of 3 runs, the
launcher's of 9. Release builds, one each, with the store partly warm: scootnotify 38 s,
scootlaunch 20, scoot-greet 18, scootbg 15, scootlock 10. Tests of one package after
an edit: 5 to 16 s. Scripts: `notify-frost-cost.sh`, `launch-index.sh`.

## What Blood made better

- **Memory with cards at scale 2 is about half of Rust's.** The picture is blurred in
  place and held only while something is over it.
- Frost is there from the first picture when there is one output.
- After a reload that moves the corner, cards and their frost move together.

## What Blood made different

- `Claim` is a value that a model walks through; the kernel is only at its rim. Safer:
  the order of unlinking and unlocking is proven, not remembered.
- `Hearing { Both, Setting, Deaf }` says what scoot is asked for, so an older scoot
  that knows no toasts still tells of the accessibility setting.
- A function's `needs` names the services it takes. Of 74 in the five apps that took the
  whole `Host`, two are left: scootnotify's `main` and `serve`, which hand out layers.

## Bugs found

- Blood, older than this round: a card on its way into the bar's bell could cover no
  pixel. Nothing was committed, so no frame callback came, and the surface, the font and
  the letters stayed until something else happened. `bench/notify-rest.sh` fails on the
  old build (5 of 6 cards) and passes now.
- Rust: after a reload that moves the corner, live cards stay where they were, while
  their frost is taken from the new corner.
- Rust: a card that moves away from a still pointer stays marked until the pointer moves.

## Still shaped like Rust or missing

- Solid cards give the compositor no opaque region, as Rust does.
- `scootctl` still has 50 functions that take the whole `Host`.
- Stopping has no 5 s limit as in Rust. The lock, the login screen and the portal were
  not tried with signals.
- The launcher reads its index at half of Rust's speed, and a new wallpaper costs more
  than twice as much.
- A lock picture alone proves little: `lock-parity.sh` with a program that is missing
  compares empty screens. `NOTHING RUNS` in its text files says so.
- Never met: a real greetd, PAM or screen.
