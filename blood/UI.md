# The toolkit for apps with a surface, and the lock

`scootui` is what an app needs to put something on the screen. `scootlock` is
its first user, and matches the Rust locker from outside. The launcher is its
second (`LAUNCH.md`). The login screen and the notification popups come next.

## What is there

| Where | What |
|---|---|
| `scootui/shell`, `surface`, `seat` | One value, `Shell`: outputs, lock and layer surfaces, parts of them (subsurfaces), whole and fractional scale, frame pacing, keyboard and pointer. The app reads `News` and matches it |
| `scootui/keyboard`, `repeat` | xkb keymaps, Compose, Caps Lock, layouts, key repeat |
| `scootui/cover` | What the lock and the login screen put on each output: the ground, the time and the card, and which of it is owed |
| `scootui/list` | A list's selection and scrolling |
| `scoot-secret` | What stands beside a password, without fonts or pictures: the line it is typed in (`line`), the checker's end of the talk (`judge`), whose account it is and a process nobody looks into (`person`), a message made fit to show (`words`) |
| `scootui/draw` | The password screen: ground, clock, card, avatar, text |
| `scootlock/core`, `covers` | The lock's rules, no I/O: what may be typed, asked, shown and when it opens; which output has the card |
| `scootlock/checker` | The locker's end of the talk with the password checker |
| `scootpam`, `scootlock-check` | The checker: a program of its own that asks PAM |

To draw: `shell.open(id, changed)` says which rectangle this buffer needs,
`put` copies it, `show` commits. `bench/layer-probe` is a whole app in 60 lines.
To install, `scootlock-check` must lie beside `scootlock`.

## When it opens

Only after a yes. `Do.Open` holds a `Yes`, and only `checker.blood` can make one,
from the one packet `Y` that answers a question it sent.

- The checker says that it is ready before the lock is asked for. No checker, no
  lock: a session that nothing can open is worse than an open one.
- If the checker dies, the lock stays and the next Enter starts another.
- If the locker dies, the compositor keeps the session shut and a new locker can
  take over. Its checker goes with it.
- The password is typed into locked memory that core dumps and forked children do
  not get. It is wiped when it is sent, cut or forgotten, and the key events it
  came from are wiped in the socket's buffer. Two copies are out of reach: the
  kernel's, while a packet is on its way, and the one PAM frees itself.

## What is proven, and how

- Every order: `verify` walks the lock's states with a checker that may answer,
  stray or die (806 states) and outputs that come, go and darken (429 states). The
  lock opens only after a yes to a question in flight.
- `bench/lock-parity.sh`: 25 scenes in headless sessions of their own, for Rust,
  Rust again, and Blood. Words and exit codes are the same but for the reasons
  given for a torn look file and a torn picture. All 62 screenshots are the same,
  byte for byte. (When the minute changes between two, Rust differs from itself.)
- `bench/lock-pixels`: 11,670 frames drawn by both. Only avatars from JPEG files
  differ, by 3 of 255 at most: the decoders differ.
- `bench/lock-faults.sh`: checkers killed idle, asked and with a yes on its way; a
  killed locker; no checker; memory and files closed to the same user; no password
  in logs or on command lines.
- `bench/lock-check`: the PAM code against a pretended PAM built into the test
  program, which has no libpam in it.
- The shell against a compositor played in the test: random orders of sizes,
  scales, releases and frames, checked pixel by pixel from the damage alone.
- Command lines, notes, checker packets, the picture index and keymaps take
  random or damaged input.
- A keystroke, a frame and a new minute allocate nothing (`@budget`).
- 34 bugs planted in the lock and the shell (`bench/planted/lock.txt`): four lived at
  first, each got a better test, now all are caught. Of 16 in the drawing 15 were
  caught; the last removed a condition that did nothing, now deleted.

**Fonts made to be too much.** A font may come with a look, and the lock draws with it. Glyphs name other
glyphs, so 864 bytes can ask for ten million, and variations move every point thousands of times. So
`scootui/draw/budget.blood` counts a glyph's parts, points and moves from its headers before any is read:

- A glyph beyond the budget is a box, and the app says so in one line of its log. A font whose small letters or
  digits are beyond it is not taken, and the next is.
- The budget is 256 parts, 16,384 points, 262,144 moves, 128 KB to fetch and 8 deep. The most in 744 faces
  was 52, 4,261, 37,740, 11 KB and 5.
- `bench/font-bombs.py` makes 14 such fonts: each is refused or drawn in under 10 ms of processor time. The real
  `scootlock`, beside a checker that asks no PAM, locks with each, refuses a wrong password and takes the right one.
- `bench/font-probe` draws every letter of a font: 177,794 letters of 81 files (DejaVu, Inter, JetBrains Mono, Noto CJK)
  are the same to the pixel as before the budget. Nerd Fonts were not at hand.

## Measured

In the shared VM under load, 2026-12-24, medians: 1920x1080, seven runs each in
turn (`bench/lock-cost.sh`), builds and edits as `bench/lock-build.sh` does them.

| | Rust | Blood |
|---|---|---|
| Release build from nothing | 259 s | 71 s |
| after an edit | 76 s | 4.6 s |
| Tests after an edit | 18.7 s to build only | 2.5 s, built and run |
| CPU to lock and draw | 36.9 ms | 29.4 ms |
| CPU for a key | 2.02 ms | 0.93 ms |
| CPU for a wrong password | 25.6 ms | 13.9 ms |
| CPU at rest | 0 | 0 |
| Memory, all kinds | 17.1 MB | 11.4 MB |
| of it private | 3.1 MB | 4.1 MB |

Both hide their memory, so the kernel gives no PSS: these are resident pages of
the locker, and for Blood also of the checker. Shared libraries count in full.
Blood's private part is larger. Rust's tests were built, not run: some start PAM.

## What Blood made better

- The yes is a type, so opening without one does not compile.
- The rules are one enum of stages. A model walks all of them in seconds.
- PAM and its modules run in another process. One that crashes costs one try; in
  Rust it takes the locker with it.
- The ground is drawn once, in strips, into memory that is then given away. Only
  the two small bands that change stay. Rust keeps whole frames.
- A key repaints the field, not the card.

## Still shaped like Rust or missing

- The screen reader came later: `GREET-UI.md`. The table above was measured without it.
- `scootlock-check` was built but never run: real PAM was out of bounds here. Try it
  by hand before anyone relies on it, with a second way into the session.
- Fonts: one file, `--font`, the look's, or the usual places. No lookup by family
  name, no fallback for missing letters, no `.ttc` or CFF `.otf`.
- `--version` prints a placeholder.
- Buttons, menus and icons are not in `scootui` yet, only the line and the list.
- Layer surfaces and the pointer were tried in a real session at three scales, but
  have no model like the lock's surfaces.
- `scootpam/converse.c` is one line of C. Blood 0.0.20 can write a function that C
  calls, but refuses every way found here to take its address.

## Bugs found in Rust

- It locks before it knows that passwords can be checked. If PAM cannot start,
  that shows only after the first Enter, in a session already shut.
- When its PAM thread ends, the locker exits and leaves the session locked with no
  password field, until something starts another locker.
- Without a font it asks to be woken for motion that it does not draw.
