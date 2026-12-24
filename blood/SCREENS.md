# Where the compositor's pictures go

`blood/scoot` can be headless, a window in another compositor (`--nested`), or on a
real screen (`--tty`). **`--tty` has never met real hardware.** It runs from start to
end on a pretended card, seat and input devices (`SEAT.md`). What a person must
still try is at the end; do not start it on a machine whose session you need.

    /tmp/scoot --nested -- foot
    /tmp/scoot --headless --renderer gpu        # see GPU.md

| Files in `scoot/` | What | I/O |
| --- | --- | --- |
| `plan` | what to draw and where it changed; both renderers use it | none |
| `swap`, `pace` | which buffer the display may be given, and when | none |
| `paint`, `glass`, `renderer` | the CPU, the GPU, who of the two | memory, GL |
| `host`, `nested` | the window's size; the window | a socket |
| `monitor`, `connectors` | flips, a seat taken and given back, sizes, terminals; plugs and controllers | none |
| `drm`, `seatd`, `devices` | the kernel; libseat and libinput | devices |
| `head`, `tty`, `stage` | one screen; all of them with the seat; the server's side | devices |
| `offer`, `nested_gpu`, `nested_fingers` | which GPU the host names; buffers handed to it; its touchpad | none; GBM; a socket |
| `gesture`, `touchpad`, `tablet` | swipes; tablets and pens | none |
| `screen` | the server's side of a window or a screen | all of these |
| `input`, `wheel`, `hand` | what hands did; scrolling; the pointer in the picture | none |
| `args` | the command line | none |

## What is proven, and how

- **`--nested`**: 16 steps in a headless Rust scoot (typing, clicks, wheel, resizing,
  fullscreen, focus away and back): all 32 pictures, outside and inside, have the
  same pixels as with the Rust one inside, and the answers are the same but for
  process ids (`bench/nested-compare.sh`).
- **Headless** after all this: 35 of 35 pictures and 66 of 66 answers as in Rust.
- **The GPU**: `GPU.md`.
- **Every order of events**, by `pkg/verify`: what a host says about size (76
  states), and a screen that shows, refuses, answers late or never, is taken away
  and comes back, with up to 3 frames (779 states). It is never asked for anything
  while it is someone else's, never given a buffer it reads, never takes one answer
  for another, and a frame that is owed always gets there. **The pretended kernel is
  what I believe the real one does.**
- **`drm` and `seatd`**: `bench/kms-layout.sh` compiles every request number, field
  offset and most function shapes against the headers of libdrm, libinput and
  libseat. That the calls work together is shown in `SEAT.md`.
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

- `--tty`: see `SEAT.md`.
- Options Rust has and this one refuses: `--private-look`, `--print-default-config`.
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

The pretended machine has shown the logic. Left is what only a real driver, a real
screen and real hands can tell. Take a machine that nobody needs just then.

**Before**: `ssh` into it from another one and keep that open. Go to a free text
terminal (Ctrl+Alt+F3) and log in. Start every step with

    bench/seat-try.sh /path/to/scoot 120 -- foot

It ends scoot by itself after 120 seconds, whatever the screen shows, and packs the
logs, the kernel's words about the screens and the growth of the process into one
file to send. No key that was pressed is in it.

**The way back**, in this order: wait for the end; Ctrl+Alt+F1; over `ssh`,
`pkill -x scoot`; if the text console stays dark after that, `sudo chvt 1; sudo chvt 3`.

| | Do | It is right when | If not |
| --- | --- | --- | --- |
| 1 | Start, touch nothing, wait for the end | foot is there, red is red, edges are straight, then the console is back | the way back; send the file, and stop here |
| 2 | Type, point at all four edges, scroll with a wheel and two fingers, swipe with three | as on any desktop; caps lock lights up | wait for the end |
| 3 | Ctrl+Alt+F1 and back, ten times, some with a key held | the whole picture each time, no stuck key | stay on terminal 1 and wait |
| 4 | Pull the cable of the only screen, wait, put it in; then another screen | the picture comes back within two seconds | wait; the console comes to whatever is plugged |
| 5 | `scoot msg output-power all off` over `ssh`, then `on` | the lamp of the screen goes to sleep and wakes | the `on` again, then wait |
| 6 | `systemctl suspend`, wake it | the picture within two seconds, typing goes on | the way back |
| 7 | `kill -9` it over `ssh` | the text console is back | `sudo chvt 1` |
| 8 | 3600 seconds with a moving window | `grows` in the file does not grow | nothing is lost |

**With the GPU**, on Intel, AMD, NVIDIA or Apple, once step 1 is right. The log in the file
says which way frames go (`GPU.md`, "On a screen"); without the line "shows buffers that the
GPU draws" the rest tells nothing.

| | Do | It is right when | If not |
| --- | --- | --- | --- |
| 9 | Step 1 with `--renderer gpu` before `--` | the same picture; the log names the driver, a layout and the pointer's plane | the way back; send the file, `--renderer cpu` works as before |
| 10 | Move the pointer over windows and to all edges, over a text field | it is never doubled, cut off or behind | wait for the end |
| 11 | A video or game over the whole screen (`mpv --fs --vo=gpu-next`), then the pointer over it, a popup, back to a window | the log says "the client's own buffer", then "buffers that the GPU draws"; no flash, no old picture | leave fullscreen |
| 12 | Steps 3, 4, 5 and 6 again with `--renderer gpu` | as with the CPU | the way back |
| 13 | `scoot msg screenshot` during 11 | the picture has the video | nothing is lost |
| 14 | A terminal that prints without end, beside another window, pointer still; then a menu over it | the log says "a window on its own plane", then no more; no flash when it changes | wait for the end |
| 15 | `wlsunset -T 4000 -t 3999` (or any night light), then steps 3 and 4 | the screen is warm, also after both, and plain again when it ends | the way back |
| 16 | Apple (no cursor plane): move the pointer along all four edges and into the corners | the log says "the pointer on its own plane, an overlay"; at an edge it may say "drawn in"; no jump, no double. `/sys/kernel/debug/dri/N/state` has an overlay with an AR24 frame of 64x64 on the controller | wait for the end |
| 17 | Compare `grows` and the battery's rate (`/sys/class/power_supply/BAT*/power_now`) for `--renderer cpu` and `gpu`, each with a moving window, and `sudo bench/shown.sh 10 PID` for the same number of frames | the GPU costs less; if not, `cpu` is the better default there | |

Worth most, in this order: Intel or AMD with two screens of different refresh, then
`simpledrm` or virtio, then a machine without a first card (`boot_vga`), such as a
Raspberry Pi or an Apple one, then NVIDIA. Step 1 on each tells most of it.
