# The login screen in Blood

`SMALL.md` is about the greeter's core. This is the rest of `scootgreet`: its screen,
its supervisor, and the screen reader, which the lock now has too.

## What is there

| Files in `scoot-greet` | What they do |
|---|---|
| `flow`, `roster`, `answer`, `frame` | the talk with greetd as a core without I/O; the secret, in locked memory |
| `controls`, `corner`, `people_row`, `corner_paint` | what has the keyboard, what is open, where the buttons, sessions and people are |
| `powers` | Suspend, Restart, Shut down: logind's answers, asking twice, commands of the config |
| `greeter`, `present`, `trim` | the loop, pictures and pointer |
| `hears`, `reader` | what a screen reader is told; starting and ending one |
| `supervise`, `vigil`, `journal` | `session`: cage, signs of life, the way back to a text login, the log |

`scootlock/{hears,reader,stage}` are the same for the lock. Shared pieces added:
`scootui/{struck,toplevel}`, `scootui/draw/{fit,field_words,glyph,control,aloud}`,
`scootkit/blur`, `scootkit.proc.host`, `scoot-dbus/a11y_spoken`.

## Proven

In a headless scoot with a greetd, logind, journald and buses that are made up. The
scripts hide the machine's bus. "Same" is against Rust; Rust ran twice as the control.
Everything here was run with the final build on Blood 0.0.22 unless a line says otherwise.

| Check | Result |
|---|---|
| `greet-parity.sh`, built-in look, scales 1, 1.5, 2 | 136 pictures: 132 the same to the pixel. Two differ by Rust's bug 6, two show a random folder name and differ between two Rusts too |
| afterglow and linen | 37 pictures each, all the same |
| Talk with greetd, state files, logind calls | the same, but for the words listed below |
| `greet-session.sh`: 36 nights of the supervisor | the same but for words about broken TOML; it and cage end when they should |
| Command lines | 55 the same, words and exit codes; 200 logins without a screen the same |
| Screen reader | the walked trees are the same; of the signals, 4 `selected` of a list that is closed come from Blood only |
| The lock, `lock-parity.sh` | 73 pictures the same; what is heard is the same |
| `greet-storm.sh`: broken greetd, files, looks, pictures, outputs, at random | 812 runs, none crashed, no secret in a log. 151 of them the final build |
| Memory search (`memory`) | the password is there once while it is typed, and nowhere once it is sent, refused, given up or erased |
| Tests | scoot-greet 51, scootlock 22, scootkit 84, scootui 66, scootbg 51, scoot-dbus 88, all pass |
| `bench/planted/greet.txt`: 28 planted bugs | all caught, 4 of them only after better tests. 17 by unit tests, 11 by the scripts. On 0.0.20 |

Words that differ: no bus, no font, TOML and UTF-8 errors, where in a frame greetd
broke JSON, an unknown kind of question. None has a secret in it.

## Measured

Second VM, 6 cores, load about 5, in turns with Rust. `greet-cost.sh` (1920x1080, medians of
two sets of 9), `greet-build.sh` (medians of 3 edits).

| | Rust | Blood |
|---|---|---|
| Start to the first picture | 14.5 and 15.1 ms | **21.0 and 15.2 ms** |
| CPU for that | 10.5 and 10.2 ms | 9.5 ms |
| CPU for a key | 229 and 252 us | 138 and 143 us |
| CPU for a wrong password | 2.1 and 2.3 ms | 1.7 and 1.5 ms |
| CPU at rest | 0 | 0 |
| Memory (PSS) | 10.4 MB | 7.6 MB |
| of it private and written | 3.5 MB | **4.3 MB** |
| Release build from nothing | 31.0 s | 4.2 s |
| after an edit | 15.2 s | 2.4 s |
| Tests from nothing | 13.8 s to build only | 7.8 s, built and run |
| after an edit | 2.5 s to build only | **5.6 s, built and run** |
| Binary | 2.12 MB | **2.62 MB** |

Bold is where Blood loses or does not clearly win. The start swings between 9.5 and 26 ms.
"From nothing" keeps downloaded packages and Blood's own toolchain folder.
Rust's tests were not run, so the time after an edit is no fair comparison.

## What Blood made better

- greetd's talk, the keyboard, logind and the supervisor are cores that `pkg/verify`
  or random worlds walk through. Random layouts found bug 8 below.
- One enum says what is open, so two things cannot be.
- An answer that fits no question starts the connection anew.
- The log is written by a short process of its own, not by a thread.

## Still shaped like Rust or missing

- Never run under a real greetd, PAM, logind, journald or cage, nor on real hardware.
  Try it by hand, with a second way into the machine, before anyone relies on it.
- Touch has no test: a headless scoot cannot be touched. Only the shared code is tried.
- Rust's `scootgreet` has no `--check`, so there is none here.
- `display-font` of a look is not supported.
- No test holds the painting of buttons and people to zero allocations.
- With the screen drawn, only a stand-in for Orca was started.

## Bugs found in Rust

1. "Other..." while greetd has the turn, then a lost connection: the login goes on,
   possibly with no name.
2. A typed name, a pick while waiting, then Escape: the picked login stays in the field.
3. A refusal keeps "Or wait to type your password." at its end.
4. The help after a wrong flag of `session` leaves out `--journal`.
5. The list of people hangs over the lower edge of outputs up to about 1000 px high.
6. The caret is not painted again when a power button that had the keyboard goes.
7. On tall outputs the row of people starts where a lone avatar would.
8. On low outputs a refusal lifts the session button over the upper edge.
9. A button's name leaves the window on outputs that are lower than it. Blood does so too.

Blood differs on purpose in 5 and 8, and in: a late Enter after a question timed out
does nothing; avatars are read when first in sight; the lock wipes a password when it is sent.
