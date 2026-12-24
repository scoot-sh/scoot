# Clients that draw with a GPU

A client that draws with a GPU hands its picture over as a dma-buf, not as shared
memory. This is linux-dmabuf-v1 (version 6) and linux-drm-syncobj-v1 for
`blood/scoot`, for both renderers. Without a GPU the CPU maps the buffer and reads it.

| File | What | I/O |
| --- | --- | --- |
| `scoot/dmabuf` | formats, feedback, buffers made at once and later, every refusal, limits | none |
| `scoot/sync` | timelines, which commit waits for what, who is told when we are done | none |
| `scoot/dma`, `scoot/timeline` | the kernel's side: is it a dma-buf, reading, points in time | ioctls |
| `scoot/importer`, `scoot/fences` | the server's side of both | the two above |
| `scoot-gl/images` | EGLImages as textures | GL |

A commit whose picture is not drawn yet waits in line; the last picture stays on the
screen and everybody else goes on. A part's commits wait with the window's.

Explicit sync is offered where Rust offers it: on a real screen that the GPU draws for
(`GPU.md`).
Captures into dma-bufs are refused as in Rust.

## What is proven, and how

- **Against Rust**, CPU renderer: 12 scenes of raw requests in `compositor-talk.py`.
  What clients hear (188 lines of refusals alone) and the pixels are the same, but for
  the deliberate differences below. GPU renderer: 24 formats, at most 1 of 255 apart;
  shapes and scales at most 3.
- **A real program**: GStreamer's `waylandsink` (`compositor-video.sh`) hands over
  udmabufs. BGRx on the CPU: the same picture. NV12 on the GPU: at most 5 of 255 apart.
- **Hostile clients**: 550 random ones with real dma-bufs, pipes, sockets, folders,
  `/dev/zero` and lying strides, and as many descriptors open after as before; 2,000
  buffers in a row; `pkg/verify` walks with sync in the world's model.
- **Waiting**: real timelines of `renderD128` (early, late, never, client gone; no
  descriptor and no handle stays), and an unfinished drawing from `vgem`
  (`compositor-fence.py`, below).
- **No memory** is taken by a warm frame of dma-bufs (`@budget`).
- **Planted bugs**: `compositor-dmabuf-bugs.txt` has 43. The tests notice 39. At first
  14 of 44 went unnoticed: 9 got tests, and one was a line that did nothing and is gone.
  The four left: a size check that the kernel's `mmap` repeats, and three that a
  software GPU cannot show (telling the driver of new contents, a driver without
  modifiers, `DMA_BUF_SYNC_END`).

303 tests, all pass, also with `no-card.sh` for the GPU ones.

## What it costs

Same VM as other work (load 5 to 15), medians, by turns (`compositor-dmabuf-cost.py`, 622 by
776 pixels drawn whole each frame).

| | Rust | Blood |
| --- | --- | --- |
| CPU, a dma-buf frame | 0.52 ms | 0.33 ms |
| CPU, a shared-memory frame | 0.28 ms | 0.20 ms |
| Software GPU, a dma-buf frame | 6.2 ms | 3.3 ms |
| Software GPU, a shared-memory frame | 6.3 ms | 3.6 ms |
| Memory (PSS) of the CPU one, alone | 13.2 MB | 8.5 MB |
| Memory (PSS) with the software GPU, at the end | 84 to 92 MB | 86 to 96 MB |
| Clean release build | 199 s | 29 s |
| Release build after an edit | 114 to 134 s | 1.9 to 2.6 s |
| Tests built and run from nothing | 88 + 140 s | 14 s (303) |
| Disk: build folder with tests, or build store | 3764 MB (release alone 476 MB) | 1000 to 1700 MB |
| Tests after an edit | not timed | 3.9 to 4.5 s |

**Where Blood does not win**: memory with a software GPU, which is nearly all Mesa's. Rust
does more (XWayland and several protocols are still missing here).

## Where it differs from Rust on purpose

- A picture turned upside down (`Y_INVERT`) is shown the right way up by both renderers.
- On the GPU a descriptor that is no dma-buf is refused, and 76 formats are offered, not 57.
- Rows that lie (a stride shorter than the row, or a last row beyond the end) are refused.
- A picture that is not drawn yet waits, whether or not explicit sync is used; Rust shows it
  half drawn on the GPU and stops everybody on the CPU.
- Descriptors: each client has a share, counted with what the driver keeps.

## What Blood made better

- **The rules have no I/O**: what a client is told, and which commit waits for what, are
  walked by tests without a device.
- **One line of waiting commits per client**, with one rule for what is behind what.
- A timeline costs a handle and no descriptor.

## Still shaped like Rust, or missing

- With two outputs of which the GPU serves one, the CPU draws, and YUV shows as background.
- Overlay planes, and captures into dma-bufs (Rust has none of the latter).
- **Never tried**: a dma-buf of a real GPU, with tiled layouts, a real driver's fences,
  caches that are not coherent. `weston-simple-dmabuf-egl` was not to be had, and Mesa's GLES
  clients fall back to shared memory without a GPU, with both compositors.

## Found on the Rust side

Seen live, none fixed:

1. **An unfinished picture stops the whole desktop** with the CPU renderer: another client
   waited 10.0 s, until `vgem` gave up its fence (`compositor-fence.py`). Blood: 0.0 s.
2. With the GPU renderer such a picture is shown while it is being drawn.
3. The CPU renderer ignores `Y_INVERT`.
4. The GPU renderer takes pipes, sockets, folders and plain files for dma-bufs and says
   `created`.

By reading only: no check that a row fits its stride on the CPU.
