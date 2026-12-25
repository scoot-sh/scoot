# Drawing on the GPU

`scoot --renderer gpu` draws every frame with OpenGL ES 3 instead of the CPU, to
the same pixels. The CPU stays the default headless and nested, and on every screen that
Rust gives to the CPU. **No real
GPU was ever used**: this VM has only Mesa's software one (llvmpipe), so nothing
here says that a GPU makes scoot faster.

## How it is built

- `scoot-gl` finds `libEGL.so.1` and `libGLESv2.so.2` with `dlopen` when asked for a
  GPU, and calls them by address (`@indirect`). No C shim, no link dependency: the
  same binary starts on a machine without either library, and `--renderer cpu`
  never looks for them.
- It draws without a window or a screen (`EGL_PLATFORM_SURFACELESS_MESA`).
- `scoot/plan.blood` says what to draw and where; the CPU (`paint`) and the GPU
  (`glass`) both work from it. Surfaces keep their texture while they live, and only
  what changed is copied to it.
- The shader does the CPU's own integer arithmetic, so the pictures can be equal
  and not just alike.
- Headless, and nested in a host that takes no dma-bufs, the finished parts are read back into
  the frame in memory. **On a screen, and in a host on the same GPU, nothing is read back**: the
  GPU draws in the buffers that are shown ("On a screen" below), and memory catches up only when somebody takes a picture.

## What was compared

| | Result |
| --- | --- |
| Blood GPU against Blood CPU, 35 steps with real foot windows and a bar | 0 pixels differ in 35 of 35 |
| 24 random scenes, turned, scaled, cropped, see-through | 0 differ, alpha included |
| Rust GPU against Rust CPU, the same steps | at most 1 of 255 apart, in 34 of 35 |

On `--tty`, two screens of other sizes and scales show the same pixels with both
(`GPU_NODE=/dev/dri/renderD128 bench/seat.py`, scene `gpu`). That run found that a screen
smaller than the largest ended the compositor, and that a machine without `libEGL` did
too instead of saying so.

What the whole run cost (35 steps, about 1280x800, all on the CPU in truth):

| | Rust CPU | Blood CPU | Rust GPU | Blood GPU |
| --- | --- | --- | --- | --- |
| CPU time, ticks of 10 ms | 69 to 73 | 33 to 41 | 271 | 170 to 173 |
| Memory (PSS) | 22 to 28 MB | 10 MB | 177 MB | 119 to 152 MB |
| Until the socket answers, 3 runs | 42 to 57 ms | 10 to 13 ms | 127 to 150 ms | 73 to 81 ms |

With a software GPU, asking for the GPU costs Blood 4 to 5 times the CPU time and 12
to 15 times the memory. That is expected, and it is the reason that `auto` never
picks it. Build time: 35 s clean, the same as before the GPU code came.

## On a screen

With `--tty` a frame goes from the GPU to the screen without a copy, and a client's
buffer that covers a screen goes there without being drawn.

| File in `scoot/` | What | I/O |
| --- | --- | --- |
| `route` | which way the next frame goes, and what a refusal takes away | none |
| `planes` | which layouts both sides know; one change of the planes as the kernel reads it | none |
| `loans` | clients' buffers that a screen reads: they and their release points wait | none |
| `scoot-gl/gbm`, `targets` | buffers a card can show, and drawing in them | GBM, GL |
| `drm_planes`, `glass_screen` | the kernel's planes; drawing what a buffer lacks | ioctls, GL |
| `steer`, `trial` | which layouts a window is told of; whether the libraries answer | none; a process |
| `lane`, `lanes` | one screen's buffers, clients' frames and pointer; all of them | all of these |

- Two buffers for each screen, with layouts that both the plane and the driver name, else
  linear, else the driver's own. Each is drawn only where it is behind.
- A screen is set and lit by one atomic commit, by the old requests if the card refuses; then
  come atomic changes with the drawing's fence. The pointer has the cursor plane if it fits, or on
  a controller without one (Apple's) the highest overlay plane that reads AR24 in rows. There it
  is drawn in when less than 32 by 32 of that plane would be on the screen, as Apple's driver
  refuses such a change.
- **One window that changes by itself** lies on an overlay plane of its own when it is a client's
  own buffer, solid, straight, unscaled, without round corners and with nothing over it. Any
  doubt means that it is drawn (`feed`, `route`).
- **A client's own buffer** is shown when it is all there is to see: not locked, solid,
  whole, unturned, no corners, nothing above but a pointer on its plane. It is given back
  when the screen reads something else.
- **What is refused** falls one step: the client's buffer to a drawn one, a window back into the picture, the pointer into
  the picture, one layout to the next, and at last all of it to memory. `EBUSY` and a lost
  seat teach nothing.
- **Who gets it** is decided as in Rust (`renderer`, same lists and words): `auto` takes the
  CPU on cards that only show, in virtual machines and for software GPUs.

**Which way is in use** is in the log:

    scoot: renderer chosen requested=auto source=default tier=gpu reason=hardware-renderer driver=i915 gl_renderer=Mesa Intel...
    scoot: eDP-1 shows buffers that the GPU draws, layout 0x0100000000000002, the pointer on its own plane
    scoot: eDP-1 shows buffers that the GPU draws, layout linear, a window on its own plane, XR24 400x700, the pointer on its own plane
    scoot: eDP-1 shows the client's own buffer, XR24 1920x1080 layout linear, the pointer on its own plane

"the pointer on its own plane, an overlay" is a controller without a cursor plane. When a screen or
the seat goes, and at the end, the log counts what was shown:

    scoot: eDP-1 was given 5120 frames: 5087 that the GPU drew, 33 clients' own buffers, 0 from memory

For a span of time, and for any compositor, `sudo bench/shown.sh SECONDS PID` counts the frames that
came to be shown, by the kernel's own word, and the program's ticks meanwhile.

**A window is told what a screen could read** (`steer`): the one that fills an output what the plane below
takes, one that has played for half a second what the plane above takes. A client that follows it need not be
drawn again. A lock or a menu takes that back only after two seconds, another window over it at once.

**When the GPU's libraries fail** (`trial`): a second process loads them first and has two seconds. On a terminal the
CPU draws then, with a warning; without a screen `--renderer gpu` is refused.

"takes no buffers that the GPU draws" or "through memory from now on" say that it copies.

### How it was tried

`vkms` is a card that only the kernel pretends. `bench/vkms-room.sh` runs a compositor on
it with a seat of its own, away from the machine's. `bench/vkms-see.py` reads the planes'
framebuffers as another program would and puts them together; the sum that the kernel makes
of what it sends to the screen must agree with that.

| On vkms, 1024 by 768 | Result |
| --- | --- |
| Moments of windows, a dma-buf, the pointer, a capture, scrolling, fullscreen | kernel, planes and screenshot agree at each; Blood GPU, Blood CPU and Rust CPU: 0 pixels differ |
| Six buffers of a fullscreen client, a strip over it | the same; each buffer comes back once the next is read, none before |
| Rust GPU from Blood | at most 1 of 255 apart at scale 1; up to 28 at 1.25, where it filters otherwise |
| Scale 1.25, corners, glow, shadows at 1.5 | Blood GPU from Blood CPU: 0 differ; Rust CPU: one pixel beside a pointer in the corner, at 1.25 |
| 17 kinds of refusal, by a shim under the calls, 25 looks each | the picture stays right, and the log says why |
| A screen that is busy, or a client that leaves | the buffer that is read stays until the next is |
| 8 rounds of clients coming and going | descriptors (29) and framebuffers (5) stay the same; Rust GPU 42 and 4 |

Two screens (1600x1000 and 1024x768) on the VM's virtio card: 7 steps, Blood GPU from
CPU 0 differ on both. That card takes no `udmabuf`, from neither compositor.

| Milliseconds of CPU a frame, vkms, medians of 3 at load 17 | Rust CPU | Blood CPU | Rust GPU | Blood GPU |
| --- | --- | --- | --- | --- |
| A window that changes | 1.38 | 0.37 | **0.25** | 2.44 |
| A client's buffer over all of it | 1.72 | 0.48 | 0.23 | **0.12** |
| The pointer alone | 0.42 | 0.11 | 0.16 | 0.11 |

The "GPU" that drew the 2.44 ms is the CPU. **That and the memory of these runs are of before the
window had a plane of its own; what it costs now is in `SCREENS2.md`.**

**Planted bugs** (`bench/planted/lane.txt`): 29 of 32 are noticed, 7 of them only after the scenes
got a client's pointer, a capture, a client that leaves and a test more. The three that are not: a
refusal that waits a moment before the next way is tried (18; the picture is right), textures
kept when a screen gets other buffers (23; only the GPU's memory would tell), and release points
that do not wait for an open drawing (31; a software GPU has none, only the call is tested).
Refusals found two real bugs on the way: a GPU that broke while a client's buffer was taken in cost
the client its connection, and one that was reset once was used again.

    CARD=... bash vkms-room.sh ...          # a shell on the card, see its head
    python3 vkms-screens.py RUST BLOOD [steps full|leaks|cost|refusals|several]
    REFUSE_SO=... RUST=... python3 plants --scenes lane

### What Blood made different

- **The way is a value.** `Give` says client's, drawn or memory, with where the pointer is, and
  `Route` only ever learns to do less. `pkg/verify` walks all 1541 states: every refusal ends
  in a picture, and none in a circle. Rust spreads this over a renderer enum, flags for
  each plane and Smithay's own retries.
- **One frame, many places.** The plan is made once; a buffer, the memory copy and a new
  screen each say what they lack and get that part of it. There is no second renderer for
  reading back, and no copy that nobody asks for.
- **The two kinds of buffers share one model** of flips (`monitor`, 1159 states): a client's
  buffer is one more thing the screen may read. A lent buffer cannot be given back early
  without failing it.
- **Taking a lane away needs no GPU**: what it had goes on two lists that whoever has the
  GPU, or the card, empties. That is one way for unplugs, new sizes, faults and the end.
- **The log speaks when the value changes**; nothing is formatted for a frame, and a warm
  frame takes no memory (`@budget`, on the card).
- **Left out**, as nothing here needs it: Smithay's allocator, exporter and swapchain traits,
  a compile-time feature for the scanout tier, reference counts on framebuffers.

**Still shaped like Rust**: the driver lists and their words, on purpose; framebuffers, planes
and descriptors are plain numbers, not linear values; `Lane` is one mutable object with the
buffers of a screen in it.

**Missing**: HDR and 10-bit planes are not used; the log says for each screen what stands in the way.

## What this VM cannot tell

- **vkms and Mesa's software driver** know linear buffers only and draw at once. So
  nothing here shows a tiled layout, a plane that takes some formats and not others, bandwidth
  limits, tearing, or that any of this saves power or time. Open fences were pretended with
  `vgem`, a seat taken away and a GPU reset with a shim (`SCREENS2.md`).

- Whether any real driver gives the same pixels. The shader needs exact 32-bit
  integers and `texelFetch`, which ES 3 promises, and blends with the fixed
  function, which may round differently. Rust's 1 of 255 is that kind of rounding.
- Speed, power and memory on a GPU, and what reading back costs there.
- Really losing the GPU (reset, suspend). OpenGL's words for a reset and for no memory were
  only pretended; the CPU went on with the right picture.
- Dma-bufs that a real GPU made. Those of `udmabuf` are imported (`DMABUF.md`).

Mesa opens `/dev/dri/card0` by itself when it finds no real GPU. On a machine
where somebody's session owns that card, run everything through
`bench/no-card.sh`, which shows a program the render node alone. The GPU tests run
only there; elsewhere they pass without doing anything.

## Should scoot stand behind `pkg/gpu` instead?

No. `pkg/gpu` describes a WebGPU-like service, and the one layer it comes with
only pretends. For a compositor it lacks what matters:

- no way to take memory from outside: no dma-buf in, none out to a screen;
- textures are copied whole; there is no operation for a part, and drawing only
  what changed is most of scoot's speed;
- shaders come as WGSL, SPIR-V or the like, so a layer over GLES would need a
  translator, and one over Vulkan is a much larger piece of C calls;
- its bind groups, passes and fences are some 40 operations to serve; scoot needs 9
  (`Glass`: open, resize, texture, drop, put, fill, show, take, fault).

The wgpu host that `pkg/ui` has for Linux would bring a large C and Rust library to
link and Vulkan at run time, against no added dependency now. What is good in `pkg/gpu`
is its pretended device with faults on order, and linear handles: a texture that is
forgotten would not compile. `Glass` could have the second without the first.

## What comes next, if it is to be a real renderer

1. Try `bench/compositor-compare.sh` with `SCOOT_RENDERER=gpu` on a machine with a
   GPU: pixels, CPU time, memory. If it is not clearly cheaper there, stop.
2. Done: a client's dma-buf is drawn without a copy (`DMABUF.md`).
3. Done: it is shown without reading back ("On a screen").
