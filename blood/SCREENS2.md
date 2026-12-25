# The rest of the screen work

What a screen fed by the GPU must live through (the seat, the plug or the GPU taken away in the
middle of a frame), a changing window on a plane of its own, the pointer where a card has no plane
for it, colors by atomic changes, and GPU frames and gestures under `--nested`. How the GPU draws
is in `GPU.md`; what a person must try on a real machine is in `SCREENS.md`, steps 9 to 17.

| Files in `scoot/` | What | I/O |
| --- | --- | --- |
| `feed` | which frame goes next and which way, what each buffer lacks, which window has the plane, whose buffers are lent | none |
| `route`, `monitor`, `planes` | ways and refusals; flips; which plane is for what | none |
| `lane`, `head`, `tty` | the buffers of a screen; the screen; all of them with the seat | ioctls, GL |
| `drm_levers` | mode, gamma and color matrix in one atomic change | ioctls |
| `offer` | which GPU, layouts and sizes the host names | none |
| `steer` | which layouts each window is told of, for the plane that could read it | none |
| `trial` | whether the GPU's libraries answer, asked of a second process with a limit of 2 s | a process |
| `drm_deep`, `tty_tells` | what stands in the way of HDR; what the log says of a card | ioctls; none |
| `nested_gpu`, `nested_fingers` | GPU buffers for the host; its touchpad | GBM, a socket; a socket |

The log says which way is in use, and at the end how many frames went each way (`GPU.md`).

## What is proven, and how

- **Every order of events**, by `pkg/verify`: `feed` with a window on a plane, a pointer drawn in,
  one beside it, and a window that fills the screen (351,278, 286,696, 266,647 and 70,214 states).
  In each the screen ends with the last picture, every buffer comes back once, and none is given
  back while the screen reads it. Four slips put in on purpose are each found.
- **At each point of a real frame** (`bench/vkms-storm.py`): a shim stops the compositor between
  drawing, fence, flip and the flip's answer; then the seat goes, the screen is unplugged, the GPU
  is reset, the client leaves or the screen goes dark, and it goes on. 15 points, 12 cases each:
  180 of 180 end with the right picture, all clients there, all of their buffers but one back, and
  no descriptor or framebuffer more.
- **15 storms** of all that at random, some 260 things each, and eight turns through the real seatd: right.
- **Pictures**: 15 moments and a fullscreen client, on vkms with and without a plane for the pointer:
  what the planes show, the kernel's own sum and the screenshot agree, and Blood's GPU, Blood's CPU
  and Rust's CPU have the same pixels.
- **The pointer at scale 1.5** (`vkms-screens.py RUST BLOOD hands`): eight places, corners included, with our arrow
  and a client's own pointer. The plane is at the same pixel as Rust's in all 16, and the marked hot spot
  lies within a pixel of the point that is clicked.
- **Without a pointer plane** (`modprobe vkms enable_cursor=0`): the pictures, the pointer's 16 places, 36 points of a
  lost seat and four storms once more, all right.
- **Cards that refuse** (17 kinds, and Apple's rules: no pointer plane, overlays with alpha only,
  nothing under 32 by 32 on the screen): the picture stays right.
- **Colors** (`vkms-colors.py`): 28 checks of night light and mode setting with a color matrix, which
  the shim pretends, through a lost seat, a plug and refusals. Never tinted twice, never forgotten.
- **Two outputs** with `--renderer gpu`: both are drawn by the GPU, 0 pixels differ from the CPU's.
- **Under a host** (`nested-host.py`): 20 kinds of host, one that refuses, answers late or never, or
  goes. In a real one (`nested-compare.sh`) pictures and all 44 answers are Rust's.
- **Hostile clients** on the planes (`vkms-hostile.py`): 12 storms, half of them with a card that refuses; nobody else notices.
- **Headless** as before: 35 of 35 pictures and 66 of 66 answers as in Rust.
- **Libraries that are missing or never answer** (`gpu-absent.py`): on a terminal the CPU's picture is there after 0.1 s,
  or 2.1 s when a library is silent; without a screen `--renderer gpu` is refused.
- **Which layouts a window is told of** (`vkms-steer.py`): at 11 moments (fullscreen, a strip over it, another window
  over it, a small one that plays) the same as Rust.
- **Tests**: 538 in `scoot`, 2 in `scoot-gl`, 104 in `scootkit`, from an empty store.
- **45 planted bugs** (`screens2-plant.sh`), each noticed by a test, a picture or a run. Five were not at first: three
  needed a sharper scene or test, two a stage that had not been asked.

## What it costs

On a real Apple M2 (measured by the one who merged this; a window that changes, for each update):

| | Rust | Blood before | Blood |
| --- | --- | --- | --- |
| Updates shown a second | 47 | 60 | 60 |
| CPU | 2.86 ms | 3.6 ms | **2.10 ms** |
| System calls to the driver | 41 | 52 | **17** |
| Memory | 117 MB | | **83 MB** |

On the VM, vkms at 60 updates a second, both by turns in one run while others used the machine (CPU time for
each update, all threads; Mesa draws in software here, so the GPU rows say little about a real one):

| | Rust | Blood |
| --- | --- | --- |
| GPU: a window, the whole screen, the pointer | 0.35, 0.31, 0.24 ms | **0.19, 0.17, 0.15 ms** |
| CPU: a window, the whole screen, the pointer | 1.94, 2.41, 0.53 ms | **0.50, 0.66, 0.18 ms** |
| Memory (PSS) on a screen, GPU: at first, after a screenshot, later | 114, 113, 124 MB | **93, 101, 96 MB** |
| The same, CPU | 53, 56, 58 MB | **35, 36, 38 MB** |
| The same without a screen, GPU | 138, 146, 142 MB | **115, 111, 97 MB** |
| The same without a screen, CPU | 51, 55, 55 MB | **28, 29, 31 MB** |
A program that draws one triangle with the same driver has 78 MB, so of Blood's 93 some 15 are its own.

| Blood builds (3 jobs, on the VM, load 14) | Time |
| --- | --- |
| Release: clean; after an edit | 59 s; 2.1 to 3.0 s |
| Dev: clean; after an edit | 8.3 s; 2.8 s |
| All tests: clean; after an edit | 52 s; 14 to 29 s |

**Rust's build was not timed.** The helper that tries the GPU's libraries costs 1 to 10 ms at the start (48 ms before, 49 to 58 after, without a screen) and is gone then.

## What Blood made better

- **One model from drawing to the flip's answer.** What a buffer lacks, who has the plane and which
  buffers are lent change in one value (`Feed`) without I/O, so the seat can go between any two
  steps in a test. In Rust this is spread over Smithay's swapchain, its compositor and flags.
- **Everything is copied to the GPU before anything is drawn**, once for each change, however many
  buffers lack it. A copy after a drawing makes a real driver end its batch early; there are none left.
- **A window's plane goes with the seat.** Rust leaves it lying over the next owner's screen.
- **A silent driver is found wherever it hangs**, because the second process goes the whole way that the GPU will go.
- **The pointer has an overlay** where the card has no plane made for it.
- **A picture whose planes lie in several files** waits for all of them, not only for the first.
- The size of the mode's change, colors included, is one value: refused means the old requests, not a dark screen.

## What Blood made different

- A window must change a few times by itself before it has the plane, and keeps it a while.
- A pointer of which less than 32 by 32 would be on the screen is drawn in on a borrowed plane.
- Our GPU keeps nothing for a size that is gone, and gives its memory back after a screenshot.

## Still shaped like Rust or missing

- `Lane` is one mutable object with a screen's buffers; frames and descriptors are plain numbers.
- Round corners take a drawing for each run of pixels that are cut alike: some 20 for a frame with two windows.
- HDR and 10 bits: not used, as in Rust; the log says why.
- Never seen: two screens with planes on one card, tiled layouts, a real color matrix or gesture,
  a real GPU's reset, pointer and window on two overlays at once.
- A client's shared memory is always copied to the GPU. It could be read there without a copy
  (`udmabuf`), but only where users may open that device.

## Bugs found in Rust

1. After a switch to another seat, a window's overlay plane stays over the next owner's screen (3 of 3 times).
2. An NV12 picture whose colors are not drawn yet is shown half drawn: it waits for the first file only.
3. With `--tty --renderer gpu`, a libgbm or a driver's library that never answers holds the start for ever: its trial
   asks libEGL alone, which only hands on to the others. Without a screen the driver's library does the same.
