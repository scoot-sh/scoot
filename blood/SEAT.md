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

- **51 of 51 scenes** in one run (`seat.py`), each to a clean end: flips at two speeds,
  the seat taken 12 times at different moments of a flip, terminals, plugs, refused sizes, a
  busy card, no buffers, too few controllers, a card that vanishes, a crash and a
  start after it, power, locks, motion, colors, and 12 random storms of all that at once,
  every other one with animation. After each, every screen shows what a screenshot shows,
  pixel for pixel. Rust passes 29 of the 32 it was given; the storms, `gpu` and 6 more
  were not given to it.
- **Two screens with motion** (`moves`): a workspace slides on one, the other gets no
  frame. A swipe catches it, holds it, and let go it comes back over 27 pictures.
- **Presentation per screen** (`told`): the time is a flip of that screen, the refresh is
  its mode's: 13.33 ms at 75 Hz and 33.33 ms at 30 Hz. **Colors** (`colors`): the table is
  on its own screen only, is there again after the seat was away, and goes with its client.
- **What clients hear** of 6 plays with pens and touchpads (438 lines with hashes of the
  screen): the same as with Rust, but for four differences the script names.
- **Drawing by the GPU** (software only) on two screens of other sizes and scales, one
  wider and one taller, with round corners, deep shadows and glows: 6 steps, no pixel
  differs from the CPU's.
- **The whole desktop**: scootbar, scootbg, scootlaunch and foot on two screens, through
  a plug, another terminal and a swipe; the pictures and every log were read.
- **Each order of flips, answers, refusals and lost seats** with up to 3 frames, by
  `pkg/verify` (779 states).
- **Numbers and shapes** of every request and library function against the C headers
  (`kms-layout.sh`), also the new ones.
- **45 planted bugs** (`seat-plant.sh`). The first 32 were noticed before motion came in; the
  first 16 were planted again since, and noticed, the other 16 not. Of 14 for the parts where motion meets the
  screens, 11 were noticed at once; two needed a stricter scene, and one only drew for
  nothing, so it was dropped.
- **Nothing else moved**: 1258 tests of the workspace, 306 of them here; 35 of 35 headless
  and 32 of 32 nested pictures; 160 of 160 pictures of windows in motion, by the CPU and
  by the GPU; 47 of 48 protocol scenes (the last needs a debug build of Rust); the looks;
  a desktop of bar, wallpaper, launcher and foot under both compositors.
- **Random clients** now also pull columns and let go. That found a locker that could lose
  its lock surface by destroying one a second, refused lock had given it. Fixed.
- **Found by reading the logs**: scootbg waited a round trip for its size and was
  answered too early. Fixed, with a test.

All of this was run with Blood 0.0.22, but for the bugs 17 to 32 (0.0.20).

## What it costs

On the pretended machine, two screens (1920x1080 and 1280x720), medians of 5 by turns,
load about 8, other work on the machine (`seat-cost.py`). The system calls of Rust take
a detour here, so not all of this is the language.

| | Rust | Blood |
| --- | --- | --- |
| Start, processor time | 10 ms | under 10 ms |
| 5 s of nothing | 0 ms | 0 ms |
| 600 pointer moves in 2.5 s | 60 ms, 142 frames | 20 ms, 173 frames |
| A busy window for 5 s | 270 ms, 248 frames | 110 ms, 300 frames |
| Memory (PSS), at rest and busy | 29.2 and 30.2 MB | 27.8 and 31.2 MB |
| Program file | 11.4 MB | 4.5 MB |

The builds were timed with 0.0.20, before motion and looks came in:

| Blood builds (6 cores, load 3 to 6) | Time |
| --- | --- |
| Clean release | 34 s |
| Release after an edit | 3.5 to 3.9 s |
| `blood check` after an edit | 6.7 to 7.3 s |
| All tests from nothing; after an edit | 26 s; 3.6 to 4.8 s |

**Rust's builds were not timed**: they do not fit on the VM's disk. **Where Blood does
not win**: memory is close, as most of it is the screens' buffers, and busy it uses 1 MB
more than Rust; and `check` takes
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
10. `wp_presentation` always says 60 Hz and the time of the event loop, whatever the screen.
11. A swipe that begins while columns slide drops the slide: they jump.
12. `wp_presentation` aside, `wl_output` too says 60 Hz for every mode (Blood does the same).
