# The small parts in Blood

Shared helpers, the global shortcuts portal, the accessibility server, and the
greeter without its screen. Nothing uses them in place of Rust yet. Blood 0.0.20,
measured 2026-12-24 in the shared VM (6 cores, load 10 to 30: times are rough).

| Part | Where | Rust it stands for |
|---|---|---|
| Desktop entries, curves, version | `scootkit/{entry,ease,version,base}.blood`, `label.sh` | scoot-xdg, scoot-version, part of scoot-rt |
| Time zones | `scoot-zone` | part of scoot-rt |
| Portal | `scoot-portal`, `scootkit/lines.blood` | scoot-globalshortcuts-portal |
| Screen reader's side of a screen | `scoot-dbus/a11y*.blood` | scoot-dbus, `atspi` |
| `scootgreet login`, and the people, sessions, memory and settings of the login screen | `scoot-greet` | scootgreet without its screen |

## Proven

**Against Rust.** Rust against itself is the control in the last three.

| Script | Same as Rust |
|---|---|
| `bench/small.sh` | 200,000 desktop entries; 7,007 points on curves, at most a millionth apart; 1,210 zones over 237 years. The label is right in 6 repositories |
| `bench/portal.sh` | a fixed story, a scoot that dies and returns, 6 random days: answers, signals, exit codes; Rust's known faults (below) are filtered out |
| `bench/a11y.sh` | 6 random stories of 400 steps: 969 answers, 596 refusals, 23,983 signals, 284 keys |
| `bench/greet.sh` | 20,000 each of damaged passwd, login.defs, state files and PAM texts; 150 made-up machines; 28 command lines; 400 logins with a pretended greetd: requests, messages, exit codes |

One thing differs: of 20,000 damaged greetd frames Rust refuses 41 with half a
surrogate escape, and Blood reads them with a replacement character.

In `a11y.sh` one announcement once came a few signals later than Rust's, on a full
and busy machine. 28 more runs of that story, 16 of them on one crowded core, were
all the same. Both sides hold a commit for up to a second while a reader has a key
to answer (`KEY_WAIT`), so a longer stall is the likely cause, not a proven one.

In `greet.sh` a late answer can race the end of its pipe. In some runs one login
of 400 then differs, between two runs of Rust too.

**Every order** (`pkg/verify`, in `blood test`).

- Portal: 11,618 and 9,440 states, and 1,500 random stories. Each caller gets one
  answer; scoot holds the shortcuts of the sessions there are, no others.
- Password fields: two screens that differ only in the password give a reader the
  same bytes, over 600 stories of 50 steps.
- greetd: PAM asks, tells, refuses, breaks and raves, the person leaves and
  returns, the connection breaks. Never two sessions, none for one who left, none
  unknown to us, no wait cut short, nothing left half made without our saying so.
- Whole logins, bytes to bytes: over 8,000 ways through one, each choice up to the
  20th, then always the first. Also: every answer wiped, none in the log.

**Secrets.** `greet.sh` reads all of the running greeter's memory: no copy of the
answer after it was sent, nor after a refusal. The same look finds 4 copies in a
greeter that was made to forget the wipe. The greeter's own user may not look.

**No allocation** for a typed key, an answer to greetd, or a curve.

**Planted bugs.** 79, one at a time. 68 were caught at once. For 10 a test was
added, which now catches them. One changed nothing: that line was needless and is
gone.

## Measured

| | Rust | Blood |
|---|---|---|
| Portal: release, clean / after an edit | 58 s / 17 to 20 s | 10 s / 2.1 s |
| Portal: unit tests, clean / after an edit | 20 s / **1.3 s** | 6.6 s / 2.6 s |
| Portal: a List call | 157 us | 108 us |
| Portal: memory (PSS) | 2.9 MB | 0.47 MB |
| Portal: size | 791 kB | 396 kB |
| Screen reader: a typed key, wall | 158 to 194 us | 141 to 174 us |
| Screen reader: memory (PSS) | **565 kB** | 605 kB |
| Greeter: release, clean / after an edit | 124 s / 55 s * | 12 s / 4.5 s |
| Greeter: unit tests, clean / after an edit | 87 s / 19 to 22 s * | 19 s / 15 s |
| Greeter: CPU for a login | 2.8 ms | 1.9 ms |
| Greeter: memory while it waits (PSS) | 2.6 to 3.1 MB * | 0.79 MB |

\* Rust's greeter has its screen, fonts and keyboard in it; Blood's does not. These
will move once the screen is here. Bold is where Rust wins: the portal's tests
walk their models each time, and the screen reader's side takes 40 kB more. Its
CPU for a key is a tie (7 ticks against 7 or 8 for 3000). `bench/small-cost.sh`
measures the build and test times.

## What Blood made better

- One buffer holds an answer: typed into, framed and sent in place. It is a linear
  value, so leaving without wiping it does not compile. Rust has three types.
- The conversation and the whole login are pure, so tests need no clock, thread or
  socket, and walk orders nobody would write down.
- The portal is one thread that never waits. Rust's stops for up to 5 s per
  request while scoot is silent.
- The state file is written under a lock, so two seats do not undo each other.

## Missing, or shaped like Rust

- `scootgreet session` and `greet`: the screen, its watchdog, power buttons,
  wallpaper and look colors. Both say so and exit 2. The screen's part of
  `greet.toml` is read past.
- The accessibility server has no screen to serve yet, and was not heard through
  Orca. The portal was not run under a real xdg-desktop-portal, nor the greeter
  under a real greetd or PAM.
- From scoot-rt only what these parts use. `scootbar`'s clock does not use
  `scoot-zone` yet.
- `main.blood` of portal and greeter are run by the scripts only.
- Words: a malformed frame is not said to be so "at line 1 column 15"; TOML errors
  are worded otherwise.
- The settings and the state file keep Rust's shape, since the files do.

## Found in Rust

Seen live in the portal:

1. A bind that fails halfway leaves the shortcuts before it registered.
2. An app whose last shortcut goes is not told.
3. It says `ShortcutsChanged` again and again: 626 signals where 151 are news.

Read in the code, not reproduced:

4. Portal: it stops for up to a second redialing, and up to 5 s per request.
5. Portal: a second `BindShortcuts` forgets what the first bound. A repeated
   `CreateSession` from another sender with the same app id is answered with
   success. Any failure to get the bus name is reported as "taken".
6. Greeter: two seats that save at once can lose one's change.
7. Greeter: `login --session` reads desktop entries with a second, laxer parser
   than the list.
