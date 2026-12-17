# scootbg

The lightest wallpaper daemon for Wayland, written in Rust, in place of
`awww` (formerly `swww`), `swaybg`, `hyprpaper`, `wpaperd` and friends.
It shows a color or an image on each output, and one command changes it.

It is built for scoot and set up by scoot's own config, but it is not tied
to it: scootbg speaks only standard protocols, so it also runs on any
compositor with `wlr-layer-shell-v1` (sway, niri, Hyprland, river, labwc).

The user guide is on the site: [scootbg](https://www.scoot.sh/scootbg/),
with [the CLI](https://www.scoot.sh/scootbg/cli/),
[transitions](https://www.scoot.sh/scootbg/transitions/) and
[the `[wallpaper]` section](https://www.scoot.sh/scootbg/#the-wallpaper-section)
that scoot applies with `scootbg apply-config` at start-up and on every
reload. Testing is in [TESTING.md](../../crates/scootbg/TESTING.md).

## What it is for

- **The lowest resource use of any wallpaper daemon**, as a release gate:
  v1 does not ship while `swaybg`, `awww`, `hyprpaper`, `wpaperd` or `wbg`
  beats scootbg beyond a noise margin on a measure both can do (CPU, idle
  wakeups, memory, peak memory while decoding, binary size, startup). Every
  dependency has to justify its bytes
  ([lightest](https://linear.app/yackey-labs/issue/YAC-490)). Idle memory
  above awww's floor is the one failing class, waived for v1 by the user.
- **Colors and images**: a solid color or a PNG, JPEG, GIF or WebP image
  (a file or a cached `http(s)` URL) per output, changed live and restored
  at login.
- **Seamless in scoot**: a `[wallpaper]` section is all it takes; no
  autostart entry or session script.
- **Free when idle**: no timers, frame callbacks or wakeups once a static
  wallpaper is on screen; one buffer per output at most (outputs of one size
  showing one image share it), no fd held per buffer, the decoded source
  dropped once scaled.
- **GPU-free**: decoding, scaling and transitions run on the CPU into
  `wl_shm` buffers. A GPU path, if ever, is an optional tier.
- **Sharp at any scale**: buffers at the output's real device pixels,
  fractional scales included.
- **Scriptable**: a small CLI over a control socket with JSON replies.

Animated playback (GIF, APNG, animated WebP, shown today as first-frame
stills) is not v1: it is a steady CPU cost under a software renderer, so it
waits until it can be held to a per-frame budget.

## The resource budget

What scootbg costs, release builds against `scoot --headless` (a debug
build, scale 1) on a 4-CPU container with no GPU; the method and every raw number are in
[Buffers, memory and zero idle cost](https://linear.app/yackey-labs/issue/YAC-1100).
The image is a 6000×4000 JPEG, `fill`.

| What | Result |
|---|---|
| **Idle**, 60 s windows, a color or the image on 3840×2160 | 0 context switches and 0 CPU ticks in every window (`/proc`); `perf stat` counts no task-clock, context switch, page fault or wakeup: the daemon never runs. One thread. |
| **Memory at rest with the image**, 1× 1920×1080 | RSS 12.3–12.4 MB, PSS 7.1–7.3 MB (the 8.1 MB buffer is shared with the compositor, so PSS counts half); anonymous 456 kB, `[heap]` 40 kB; 8 fds |
| 1× 3840×2160 | RSS 36.7–36.8 MB, PSS 19.4–19.5 MB; anonymous 564–572 kB, `[heap]` 40 kB; 8 fds |
| **2× 3840×2160** | **RSS 36.7–36.8 MB, PSS 19.4–19.6 MB**, the same as one output: both show one 32.4 MB buffer's pixels |
| Memory at rest with a color (a single-pixel buffer: no shared memory at any size), on 3840×2160 | RSS 4.0 MB, PSS 2.8–2.9 MB; anonymous 208–216 kB |
| **Peak while changing** the image on 2× 4K | 120.4–120.7 MB; 87.9–88.1 MB for a first image |
| **Startup**, `scootbg daemon` to its first answer | 1.8–2.5 ms |
| to a color on screen (a `set` sent at once, answered after the commit and a round trip) | 3.0–4.1 ms |
| to the image on one 4K output, likewise | 450–476 ms, one decode |
| **to a restored image** on one 4K output (the state file names the JPEG) | 451–497 ms to the first `query` that reports it shown: one decode ([Restoring the last wallpaper at startup](https://linear.app/yackey-labs/issue/YAC-1103)) |
| Saving a choice | 23–33 µs on the loop, medians (build the text, hand it over); the atomic write on a thread of its own, medians 334–455 µs, worst 1.0–54.5 ms per 200, on ext4 |
| **`apply-config`**, a color on 2× 1600×1000: with no daemon (it starts one) / unchanged / changed, to on screen | medians 5.61–6.90 / 1.86–1.96 / 2.31–2.55 ms over two runs (a `set` 2.34–2.39 ms; `daemon` then `set` from cold 4.01–4.27 ms); the daemon it starts idles like any other: 0 context switches and 0 CPU ticks in 30 s, 1 thread, 8 fds, RSS 3,968 kB ([record](https://linear.app/yackey-labs/issue/YAC-399)) |
| File descriptors | 8 whatever is shown: a buffer's memfd is closed once the compositor has it |

## Standards

scootbg is held to the compositor's bar (the root `CLAUDE.md`), and on top
of it, as the user set it, speed and safety are not traded against each
other:

- **Pure Rust, no C.** No `libc` crate, no `-sys` crate that links a
  library, no build script that compiles C; the Rust standard library's own
  glibc, `libm` and `libgcc_s` are the exception. `wayland-backend`'s and
  `wayland-sys`'s `client_system` and `log` features stay off: `log` makes
  `wayland-backend/build.rs` compile C shims even for the pure-Rust backend.
  Without it the backend reports errors with `eprintln!`, which
  `crates/scootbg/src/daemon/crash.rs` guards against.
- **`#![forbid(unsafe_code)]` in `scootbg`.** The only `unsafe` is in
  `scootbg-mem` (the global allocator that returns large blocks to the
  kernel, the `wl_shm` mapping, and the handler for SIGTERM, SIGINT and
  SIGHUP), each block with a written safety argument. It is not named
  `-sys` because it binds no native library.
- **A signal stops the daemon as `scootbg kill` does.** The handler only
  wakes the loop, which waits up to 2 s for the last save (4 s for several
  profiles') and exits; a loop stuck in a system call is ended by SIGALRM
  after 5 s. A socket left by a
  crash is harmless because a lock, not the file, says a daemon is alive
  ([record](https://linear.app/yackey-labs/issue/YAC-1094)).
- **Malformed input never panics where it can be avoided.** Sizes and file
  contents are validated before a decoder or the scaler sees them; a bad
  file is an error reply. A panic aborts the daemon.
- **Dependencies are weighed on safety as well as weight**: their `unsafe`,
  upstream fuzzing and RustSec record. Where a dependency is not fuzzed
  upstream, scootbg fuzzes the path through it (decode, crop, scale, pack;
  [TESTING.md](../../crates/scootbg/TESTING.md)). The audit:
  [dependencies](https://linear.app/yackey-labs/issue/YAC-1095).

The design (restore, `apply-config`, the control protocol), the
measurements and the comparison with other daemons are in Linear:
[scootbg: design spec and measurements](https://linear.app/yackey-labs/document/scootbg-design-spec-and-measurements-6ba486af4814).
