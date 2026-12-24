# Drawing on the GPU

`scoot --renderer gpu` draws every frame with OpenGL ES 3 instead of the CPU, to
the same pixels. The CPU stays the default everywhere and always works. **No real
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
- The finished parts are read back into the same frame, so screenshots, the nested
  window and dumb buffers need not know who drew. **That copy is also why this is
  not yet a renderer worth choosing on a screen.**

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

## What this VM cannot tell

- Whether any real driver gives the same pixels. The shader needs exact 32-bit
  integers and `texelFetch`, which ES 3 promises, and blends with the fixed
  function, which may round differently. Rust's 1 of 255 is that kind of rounding.
- Speed, power and memory on a GPU, and what reading back costs there.
- Losing the GPU (reset, suspend). The code falls back to the CPU; only the
  "too large" and "will not start" ways were tried.
- **Dma-bufs.** They were not imported: nothing here can make one (`udmabuf` is not
  permitted, and llvmpipe renders to plain memory), so the code could not have been
  tried even once. `Driver.create_image` and `image_target`, the two calls it
  needs, are declared and never called.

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
2. Import dma-bufs (`linux-dmabuf` with feedback): only that lets a client's
   GPU buffer be drawn without a copy. Today clients are offered shared memory
   alone.
3. Show without reading back: render into GBM buffers and flip those.
