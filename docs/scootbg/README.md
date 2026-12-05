# scootbg

The lightest wallpaper daemon for Wayland, written in Rust, in place of
`awww` (formerly `swww`), `swaybg`, `hyprpaper`, `wpaperd` and friends.
It shows a color or an image on each output, and one command changes it.

It is built for scoot and set up by scoot's own config, but it is not tied
to it: scootbg speaks only standard protocols, so it also runs on any
compositor with `wlr-layer-shell-v1` (sway, niri, Hyprland, river, labwc).

> **Status: early.** The daemon exists (`crates/scootbg/`, with its
> `unsafe` in `crates/scootbg-mem/`): `scootbg daemon` connects, tracks
> every output as it comes and goes, and gives each one a `background`
> layer surface. **Solid colors and images work**: `scootbg set '#rrggbb'`
> or `scootbg set PATH` (PNG, JPEG, GIF, WebP) with a fit mode, on every output
> or one (`--output NAME`), and `scootbg clear`, drawn at each output's
> real device pixels, fractional scales included; `query` reports what
> each output shows, and `version` and `kill` work. **The wallpaper is
> restored at the next start**, per profile ([below](#restore)).
> **In scoot, a `[wallpaper]` section is all it takes**: scoot runs
> `scootbg apply-config` with it at start-up and on every reload
> ([below](#apply-config-scoots-wallpaper-section); the section itself is
> in [the `[wallpaper]` section](https://www.scoot.sh/scootbg/#the-wallpaper-section)),
> and the Nix modules install scootbg for it.

## What it is for

- **The lowest resource use of any wallpaper daemon.** Not a goal but a
  release gate: v1 does not ship while any competitor beats scootbg,
  beyond a noise margin, on any measure both can do (CPU, idle wakeups,
  memory, peak memory while decoding, binary size, startup). The
  competitors are `swaybg`, `awww`, `hyprpaper`, `wpaperd` and `wbg`, on
  the same machine, with the table published here. Every
  dependency has to justify its bytes. See
  [`backlog/lightest.md`](https://linear.app/yackey-labs/issue/YAC-490). **Measured, and it does
  not pass**: its one failing class, idle memory above the floor (9 rows
  on each compositor, where awww holds 1.0–1.5 MiB less), is waived for
  v1 by the user (2026-09-28); every other row is a win or a tie
  ([the comparison](#against-the-other-daemons)).
- **Colors and images.** A solid color or a PNG, JPEG, GIF or WebP image per
  output — a file, or an `http(s)` URL downloaded once and cached —
  changed live with one command and restored at login. That is
  v1.
- **Seamless in scoot.** A `[wallpaper]` section in scoot's `config.toml`
  is all it takes: scoot starts scootbg and re-applies the section on
  `scoot msg reload`. No autostart entry, no session script.
- **Free when idle.** A static wallpaper costs nothing after it is on
  screen: no timers, no frame callbacks, no wakeups, one buffer per output
  at most (outputs of one size showing one image share one), no file
  descriptor held per buffer, and the decoded source image dropped once it
  is scaled. Measured: [the resource budget](#the-resource-budget).
- **GPU-free.** Decoding, scaling and transitions all run on the CPU
  into `wl_shm` buffers, the same bar the compositor holds itself to for
  webtop and no-GPU boxes. A GPU path, if ever, is an optional tier.
- **Sharp at any scale.** Buffers are drawn at the output's real device
  pixels, fractional scales included, never scaled up by the compositor.
  Working, and measured ([below](#measured-so-far)).
- **Scriptable.** A small CLI over a control socket with JSON replies, like
  `scoot msg`, so an agent or a script can set, query and clear wallpapers.

Transitions (bloom, curtain, dawn and dusk along a field made from the
new picture; fade, a feathered wipe with an angle, a feathered grow from
a point, and `none`, with a duration, an easing curve and an optional
glow) work: `scootbg set ... --transition bloom`, the seven `[wallpaper]`
keys, and the control protocol's transition fields ([below](#the-control-protocol),
[Transitions](https://www.scoot.sh/scootbg/transitions/)). Frame-by-frame
playback of animated images (GIF, APNG, animated WebP — currently shown
as first-frame stills) is the next milestone, not v1. They are
the features people move to
awww for, and they are also a steady CPU cost under a software renderer,
so they arrive once the static path is measured and they can be held to a
per-frame budget.

## The resource budget

What scootbg costs, measured against `scoot --headless` (a debug build,
scale 1) on a 4-CPU Claude Code web container with no GPU, release
builds; the method and every raw number are in
[Buffers, memory and zero idle cost](https://linear.app/yackey-labs/issue/YAC-1100).
The image is a 6000×4000 JPEG, `fill`.

| What | Result |
|---|---|
| **Idle**, 60 s windows, a color or the image on 3840×2160 | 0 context switches and 0 CPU ticks in every window (`/proc`); `perf stat` counts no task-clock, context switch, page fault or wakeup: the daemon never runs. One thread. |
| **Memory at rest with the image**, 1× 1920×1080 | RSS 12.3–12.4 MB, PSS 7.1–7.3 MB (the 8.1 MB buffer is shared with the compositor, so PSS counts half); anonymous 456 kB, `[heap]` 40 kB; 8 fds |
| 1× 3840×2160 | RSS 36.7–36.8 MB, PSS 19.4–19.5 MB; anonymous 564–572 kB, `[heap]` 40 kB; 8 fds |
| **2× 3840×2160** | **RSS 36.7–36.8 MB, PSS 19.4–19.6 MB**, the same as one output: both show one 32.4 MB buffer's pixels (69.2 MB and 35.7–35.8 MB before ticket 8) |
| Memory at rest with a color (a single-pixel buffer: no shared memory at any size), on 3840×2160 | RSS 4.0 MB, PSS 2.8–2.9 MB; anonymous 208–216 kB. 3.6–3.7 MB before ticket 9: saving the choice touches 340–370 kB more of clean code pages (the daemon's own, libc's thread start), not heap |
| **Peak while changing** the image on 2× 4K | 120.4–120.7 MB (152.9–153.0 MB before ticket 8); 87.9–88.1 MB for a first image |
| **Startup**, `scootbg daemon` to its first answer | 1.8–2.5 ms |
| to a color on screen (a `set` sent at once, answered after the commit and a round trip) | 3.0–4.1 ms |
| to the image on one 4K output, likewise | 450–476 ms, one decode (714–820 ms for the build before ticket 9 in the same runs, two decodes; a `set` once the output is configured takes 437–468 ms) |
| **to a restored image** on one 4K output (the state file names the JPEG) | 451–497 ms to the first `query` that reports it shown: one decode ([Restoring the last wallpaper at startup](https://linear.app/yackey-labs/issue/YAC-1103)) |
| Saving a choice | 23–33 µs on the loop, medians (build the text, hand it over); the atomic write on a thread of its own, medians 334–455 µs, worst 1.0–54.5 ms per 200, on ext4 |
| **`apply-config`**, a color on 2× 1600×1000: with no daemon (it starts one) / unchanged / changed, to on screen | medians 5.61–6.90 / 1.86–1.96 / 2.31–2.55 ms over two runs (a `set` 2.34–2.39 ms; `daemon` then `set` from cold 4.01–4.27 ms); the daemon it starts idles like any other: 0 context switches and 0 CPU ticks in 30 s, 1 thread, 8 fds, RSS 3,968 kB ([record](https://linear.app/yackey-labs/issue/YAC-399)) |
| File descriptors | 8 whatever is shown: a buffer's memfd is closed once the compositor has it |

## Standards

scootbg is held to the same bar as the compositor (see the root
`CLAUDE.md`): no allocation on per-frame paths, crash or hang paths treated
as data loss, edge cases (zero outputs, hotplug mid-decode, a 20000×20000
image, a truncated file) considered explicitly, benchmarks before and after
anything on a hot path, and the full per-feature cycle with independent
review before merge. On top of that, as the user set it, speed and
safety are not traded against each other:

- **Pure Rust, no C.** No C calls and no C dependencies: no `libc` crate,
  no `-sys` crate that links a library, no build script that compiles C.
  The honest exception is the Rust standard library itself, which on
  `*-linux-gnu` links glibc, `libm` and `libgcc_s`. `wayland-backend`'s
  and `wayland-sys`'s C-bringing features stay off: `client_system`
  links libwayland, and `log`, although it only adds the pure-Rust `log`
  crate as a dependency, makes `wayland-backend/build.rs` compile two C
  shims (`src/sys/*/log_shim.c`) with `cc`, even for the pure-Rust
  backend. (Checked against the pinned fork, `70f81e00`.) Without
  `log`, the backend reports errors with `eprintln!`, so the daemon
  guards against that instead: see `crates/scootbg/src/daemon/crash.rs`.
- **`#![forbid(unsafe_code)]` in `scootbg`.** The only `unsafe` is
  isolated in one small crate, `scootbg-mem`:
  - the global allocator that returns large blocks to the kernel;
  - the `wl_shm` buffer mapping.

  Signals are deliberately not caught: SIGTERM and friends kill the daemon
  with their default action, and the stale socket file it leaves is
  harmless (a lock, not the file, says a daemon is alive). Catching them
  would have taken a third `unsafe` module on unstable rustix APIs; see
  [the record](https://linear.app/yackey-labs/issue/YAC-1094).

  It is named for what it owns rather than `-sys`, which by Cargo
  convention means bindings to a native library, the one thing it
  exists to avoid. Every `unsafe` block there has a written safety
  argument.
- **Malformed input never panics where it can be avoided.** Sizes and
  file contents are validated before they reach a decoder or the scaler,
  and a bad file is an error reply. A panic aborts the daemon.
- **Dependencies are weighed on safety as well as weight:** how much
  `unsafe` they carry and what for, whether they are fuzzed upstream, and
  their RustSec record. Where a dependency is not fuzzed upstream,
  scootbg fuzzes the path through it: a `cargo fuzz` target over decode,
  crop, scale and pack, on the stable toolchain
  ([testing.md](../../dev/research/scootbg-testing.md)).

The audit behind these rules, and the one measured cost they carry (CPU
per change from the safe scaler), is in
[`backlog/resolved/dependencies-done.md`](https://linear.app/yackey-labs/issue/YAC-1095).

The design (how it works, restore, `apply-config`, the control protocol), the measurements and the comparison with other daemons are in Linear: [scootbg: design spec and measurements](https://linear.app/yackey-labs/document/scootbg-design-spec-and-measurements-6ba486af4814).
