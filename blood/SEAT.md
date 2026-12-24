# scoot on a real screen: seat, screens and input

What `scoot --tty` does with the card, the seat and hands. **It has never met real
hardware.** It runs from start to end on a pretended machine, and so does the Rust
one, for comparison. What a person must still try is at the end of `SCREENS.md`.

## What is there

- **Every connected screen is an output**, named after its connector (`DP-1`), each
  with its own mode, scale, place, pace and controller. Plugs, other sizes and moves
  between connectors are followed; at most 8.
- **The seat** is given back at once when asked for, also in the middle of a flip, and
  taken again. A screen that refuses a size gets the next one. A lost card ends the
  picture and not the session.
- **Input**: keys, pointer, wheel, and new: swipes over the columns and workspaces
  (`[gestures]`), gestures for clients, tablets and pens (tablet-v2), and the lights
  of num, caps and scroll lock.
- **Screen power** by the connector's switch (DPMS).
- **Motion**: windows slide, fade and change looks on each screen at that screen's pace;
  one where nothing moves is left alone. Fingers pull the columns also while they slide.
  Let go of, the columns go on from where the fingers left them.
- **Presentation times** (`wp_presentation`) of the screen a window is on: when the card
  says it was shown, and how long one refresh of its mode takes.
- **Gamma tables** (`wlr-gamma-control`), as long as the card says, for each screen.

| Files in `scoot/` | What | I/O |
| --- | --- | --- |
| `connectors` | what a plug means, and who gets which controller | none |
| `monitor`, `swap`, `pace` | one screen's flips, buffers and rhythm | none |
| `gesture`, `touchpad`, `tablet` | swipes; what they and pens do to the desktop (how far columns are from their place is `motion`'s) | none |
| `head`, `tty` | one screen with its buffers; all of them with card and seat | devices |
| `drm`, `seatd`, `devices` | the kernel; libseat and libinput | devices |
| `stage` | whose turn it is, and the outputs clients have for the screens | through `tty` |

## The pretended machine

`bench/standin/`: a preloaded library in the places of libseat, libinput, libudev and
the card's system calls, and a Python program that plays the machine. The compositor
runs unchanged in a sandbox without `/dev/dri`, `/dev/input`, `/run` or a terminal,
so nothing of the user's session can be reached. It was written from the headers and
documentation of the kernel and the libraries, and refuses what they refuse: calls
without the seat, wrong sizes and numbers, a second flip under way, drawing in a buffer
that is read. The Rust scoot runs on it too, which shows that it is not made for Blood.

    bench/standin/make.sh /tmp/standin.so
    STANDIN_SO=/tmp/standin.so bench/seat.py /tmp/scoot              # all scenes
    STANDIN_SO=/tmp/standin.so bench/seat-talk.py RUST_SCOOT /tmp/scoot

LOCKER, APPS and GPU_NODE add the scenes that need other programs or the render node.

## What is proven, and how

- **48 of 48 scenes** in one run (`seat.py`), each to a clean end: flips at two speeds,
  the seat taken 12 times at different moments of a flip, terminals, plugs, refused sizes, a
  busy card, no buffers, too few controllers, a card that vanishes, a crash and a
  start after it, power, locks, and 12 random storms of all that at once. After each,
  every screen shows what a screenshot shows, pixel for pixel. Rust passes 26 of the 29
  it was given. The storms, `gpu` and 6 scenes where it is known to do otherwise, or that
  are for Blood's own script, were not given to it.
- **What clients hear** of 6 plays with pens and touchpads (438 lines with hashes of the
  screen): the same as with Rust, but for four differences the script names.
- **Drawing by the GPU** (software only) on two screens of other sizes and scales: 6
  steps, no pixel differs from the CPU's.
- **The whole desktop**: scootbar, scootbg, scootlaunch and foot on two screens, through
  a plug, another terminal and a swipe; the pictures and every log were read.
- **Each order of flips, answers, refusals and lost seats** with up to 3 frames, by
  `pkg/verify` (779 states).
- **Numbers and shapes** of every request and library function against the C headers
  (`kms-layout.sh`), also the new ones.
- **32 planted bugs** (`seat-plant.sh`): all are noticed now, 26 of them only by the
  scenes. In the first round 6 were not, and 8 more only seemed to be, by flaws in the
  pretended machine and in a scene. That gave 4 new scenes, 2 tests and 5 stricter
  checks; 3 that could do no harm were replaced by worse ones.
- **Nothing else moved**: 226 tests; 35 of 35 headless and 32 of 32 nested pictures; 129
  config files and 199 damaged ones; 28 of 29 protocol scenes (the last needs a debug
  build of Rust). 70 older planted bugs were tried again: all noticed.
- **Found by reading the logs**: scootbg waited a round trip for its size and was
  answered too early. Fixed, with a test.

All of this was run with Blood 0.0.20.

## What it costs

On the pretended machine, two screens (1920x1080 and 1280x720), medians of 5 by turns,
load about 5 (`seat-cost.py`). Rust does more (looks, animation, more protocols), and its
system calls take a detour here, so not all of this is the language.

| | Rust | Blood |
| --- | --- | --- |
| Start, processor time | 30 ms | 10 ms |
| 5 s of nothing | 0 ms | 0 ms |
| 600 pointer moves in 2.5 s | 150 ms, 133 frames | 50 ms, 209 frames |
| A busy window for 5 s | 490 ms, 203 frames | 240 ms, 300 frames |
| Memory (PSS), at rest and busy | 30.1 and 30.8 MB | 26.1 and 29.6 MB |
| Program file | 11.4 MB | 2.4 MB |

| Blood builds (6 cores, load 3 to 6) | Time |
| --- | --- |
| Clean release | 34 s |
| Release after an edit | 3.5 to 3.9 s |
| `blood check` after an edit | 6.7 to 7.3 s |
| All tests from nothing; after an edit | 26 s; 3.6 to 4.8 s |

**Rust's builds were not timed**: they do not fit on the VM's disk. **Where Blood does
not win**: memory is close, as most of it is the screens' buffers
(Rust's went from 28 to 34 MB between runs), and `check` takes
longer than a build.

## What Blood made different

- **A window has one place.** `motion` alone knows how far slides, workspace changes and
  fingers take it from where the layout has it; frames, shadows, popups, screenshots and
  the screens all ask there. Rust keeps the swipe apart from the slides and drops a slide
  that a swipe meets, which jumps. Here an order of holds, releases and layout changes
  that makes a window jump fails a test (300 random walks of 40 steps, no clock needed).
- **Who can set colors is not a flag.** The world checks a gamma table by the length its
  output has; the rim gives it to a card, or to nobody. The `fixed_gamma` switch and the
  hook that swiped columns had in the stacking went.
- **Plugs are one decision.** `connectors` gets what is driven and what is plugged in, and
  says what becomes of each. It has no card, so every case is a small test.
- **Who may be asked is one flag** in `monitor`. Nothing asks the card for anything
  while the seat is someone else's; Rust does, in two scenes.
- **A lost answer costs a second**, and not the screen until the next unplug.
- **It leaves as it came**: the seat, the devices and all buffers are given back at the
  end. Rust leaves that to the kernel.
- **Exhaustive `match`** made each new kind of input name what it does behind a lock, in
  a menu and while the seat is away.

## Still shaped like Rust, or missing

- **Left out, as Rust has none**: `[input]` settings (tap to click, natural scrolling,
  acceleration), touch screens, lids. Suspend has nothing of its own in either:
  a flip that is lost over it is given up after a second.
- **No hardware pointer.** Rust uses one only when the GPU shows its frames directly.
- **No showing without reading back.** It needs GBM buffers as render targets, their
  dma-bufs as framebuffers (`ADDFB2` with modifiers) and fences. This VM's software GPU
  makes no such buffer, so not one step could be tried, and nothing was written.
- **Legacy mode setting only**, no atomic commits and no variable refresh. So gamma goes by
  the old request alone; Rust can also use an atomic commit, which Apple's driver needs.
- **`wlr-output-management` can be read, not changed**, as in Rust, which refuses every
  plan on every backend: where screens are is the config's to say.
- A screen whose switch is refused says so nowhere; Rust tells `wlr-output-power` clients.
- After an unplug, a screen that takes over another connector keeps the old name, as
  in Rust.
- Descriptors and buffers are plain numbers; linear values would find a forgotten one.
- `simpledrm`, NVIDIA and Apple are only known from their documentation.

## Found on the Rust side

Seen on the pretended machine, none fixed:

1. It flips, and turns the screens' switch, after the seat was taken away
   (`flicker` each time, `away_and_back` in one of two runs).
2. A flip whose answer never comes stops that screen for good (`lost_answer`).
3. A screen that refuses its best size stays dark (`refused_size`). A frame that was
   refused is shown only once there is other news (`stubborn_card`).
4. At SIGTERM it ends by the signal (143) and closes neither seat nor devices.
5. The vendor and the product of a tablet are swapped (Smithay).
6. A tablet that was there before the client is announced only when a pen comes near.
7. The lights of the lock keys are never lit.
8. An unknown `XKB_DEFAULT_LAYOUT` ends it in a panic with a core dump.
9. With a 60 Hz and a 30 Hz screen, both busy, it shows about 40 to 60 frames in two
   seconds on the first; Blood 80 to 120.
