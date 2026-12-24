# Where the compositor's pictures go

`blood/scoot` can be headless, a window in another compositor (`--nested`), or on a
real screen (`--tty`). **`--tty` has never been run.** It compiles, its rules are
modeled, its structures match the C headers. Do not start it on a machine whose
session you need; what to try is at the end.

    /tmp/scoot --nested -- foot
    /tmp/scoot --headless --renderer gpu        # see GPU.md

| Files in `scoot/` | What | I/O |
| --- | --- | --- |
| `plan` | what to draw and where it changed; both renderers use it | none |
| `swap`, `pace` | which buffer the display may be given, and when | none |
| `paint`, `glass`, `renderer` | the CPU, the GPU, who of the two | memory, GL |
| `host`, `nested` | the window's size; the window | a socket |
| `monitor` | flips, a seat taken and given back, plugs, sizes, terminals | none |
| `drm`, `seatd`, `tty` | the kernel, libseat and libinput; all of it together | devices |
| `screen` | the server's side of a window or a screen | all of these |
| `input`, `wheel`, `hand` | what hands did; scrolling; the pointer in the picture | none |
| `args` | the command line | none |

2,470 lines with `scoot-gl`, and about 850 of tests.

## What is proven, and how

- **`--nested`**: 16 steps in a headless Rust scoot (typing, clicks, wheel, resizing,
  fullscreen, focus away and back): all 32 pictures, outside and inside, have the
  same pixels as with the Rust one inside, and the answers are the same but for
  process ids (`bench/nested-compare.sh`).
- **Headless** after all this: 35 of 35 pictures and 66 of 66 answers as in Rust.
- **The GPU**: `GPU.md`.
- **Every order of events**, by `pkg/verify`: what a host says about size (76
  states), and a screen that shows, refuses, answers late or never, is taken away
  and comes back, with up to 3 frames (812 states). It is never asked for anything
  while it is someone else's, never given a buffer it reads, never takes one answer
  for another, and a frame that is owed always gets there. **The pretended kernel is
  what I believe the real one does.**
- **`drm` and `seatd`**: `bench/kms-layout.sh` compiles every request number, field
  offset and most function shapes against the headers of libdrm, libinput and
  libseat. Nothing was opened, so whether the calls work together is not known.
- **The pointer on a screen**: 12 random runs; every buffer equals the whole frame
  with the pointer on it, and the frame itself never has it.
- **The command line**: 11 mistakes, the same words and exit code as Rust.
- **No memory** is taken by a warm frame or a warm move of the pointer (`@budget`). The
  nested and GPU paths have no such test.
- **Planted bugs**: `BUGS=screens-bugs.txt WITH=no-card.sh bench/compositor-plant.sh DIR`
  plants 34, one at a time (give full paths). All are noticed. At first 6 were not:
  5 needed new tests, and one was a shader line that did nothing and is gone. All
  of the older 58 are noticed too.

## What it costs

The Rust scoot does much more (settings, looks, animation, about 40 protocols), so
part of each difference is not the language. Same steps, busy VM (load 12 to 18):

| | Rust | Blood |
| --- | --- | --- |
| Nested, 16 steps: CPU ticks of 10 ms | 17 to 19 | 6 to 7 |
| Nested: memory (PSS) | 16 to 22 MB | 8.9 MB |
| Nested: most memory | 44 to 47 MB | 20 MB |
| Headless, 35 steps: CPU ticks | 69 to 73 | 33 to 41 |
| Headless: memory (PSS) | 22 to 28 MB | 10 MB |

| Blood builds (6 cores) | Time |
| --- | --- |
| Clean release | 35 s |
| Edit `nested.blood`, release | 4.8 to 5.3 s |
| Clean dev; after an edit | 13 s; 4.0 to 4.4 s |
| `blood check` after an edit | 10 to 13 s |
| All tests (104 then, 106 now) from nothing; after an edit | 28 s; 7 s |

**Rust's build and tests were not timed**: its build folder does not fit on the VM's
disk (1.3 to 1.8 GB free). Where Blood does not win: `check` takes longer than a dev
build, and a software GPU is a loss for both.

## What Blood made better

- **A flip has a number**, which comes back with its answer. Rust guesses from a
  vblank's age whether it is an old one. An answer that never comes is given up after
  a second.
- **Only what changed goes to the host**, copied and announced; Rust sends the whole
  window each time.
- **The rules can be run without devices**, so taking the seat away in the middle of
  a flip is a test and not an evening with a second monitor.
- **`needs`** shows which functions can reach the kernel, libseat or the GPU. A
  **bundle** (`Machine`) keeps those lists from growing in every signature.
- **No link dependencies**: EGL, libseat, libinput and libudev are looked up when used.

## Still shaped like Rust, or missing

- One screen. More of them need `World` to have more than one output, which is
  another part of the port. Clients are told that the output is called "headless"
  even on a real one, and `scoot msg outputs` says so too.
- `--nested`: no touchpad gestures, no dma-bufs to the host.
- `--tty`: legacy KMS only, no hardware pointer, no touch, tablet, gestures or
  libinput settings (tap to click, natural scrolling), no screen power, no keyboard
  shortcuts except Ctrl+Alt+F1 to F12.
- Options Rust has and this one refuses: `--outputs`, `--config`, `--xwayland`,
  `--private-look`. There is no config file, so `--renderer` comes from the flag or
  `SCOOT_RENDERER`.
- A host that stops reading could stall a nested scoot; two buffers bound what waits
  to a few hundred bytes, so it was not seen.
- Descriptors and buffers are plain numbers. Linear values would make a forgotten
  one a compile error.

## Found on the Rust side

By reading, neither seen live, neither fixed:

1. Nested: a host that goes to another size and back within one tick leaves the
   stale size queued (`ConfigureAction::Nothing` does not clear `pending_resize`).
2. Nested: with a host whose seat is older than version 5 there is no `frame` event,
   and scrolling is never passed on.

## What somebody must try on real hardware

On a machine nobody needs just then, with `ssh` open to it. Log in on a free text
terminal (Ctrl+Alt+F3) and keep the log: `scoot --tty -- foot 2> /tmp/scoot.log`.
If the screen stays black, Ctrl+Alt+F1 should leave; else `kill` it over `ssh`.

1. It starts: foot is there, the log says `scoot: on DP-1, 2560 by 1440`, colors are
   right (red is red), edges are straight.
2. Typing, the pointer up to all four edges, buttons, a wheel, two fingers.
3. Ctrl+Alt+F1 and back, ten times, also while a key is held and while foot
   scrolls: whole picture, no stuck key, no "the screen refuses frames" in the log.
4. Unplug and plug in the same screen, then another one; start with none.
5. Suspend and resume.
6. `--mode` with a size it has and one it has not; `--gpu` with each card.
7. Close it, then `kill -9` it: the text console must come back both times.
8. A driver without a primary GPU mark (`boot_vga`), such as Apple's or a Raspberry
   Pi's, and a virtual one (virtio).
9. Leave it for an hour with a moving window: memory and descriptors
   (`ls /proc/PID/fd | wc -l`) must not grow.

An earlier step without any screen: small stand-ins for `libseat`, `libinput` and
`ioctl`, preloaded in a sandbox without `/dev/dri` and `/run`. That would run the real
calls against pretended devices. It was not done, because `--tty` was not to be run
here at all.
