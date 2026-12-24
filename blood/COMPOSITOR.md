# A compositor in Blood: feasibility trial

State: done as a trial, 2026-12-23. Not a port. `spike-compositor` is a headless
Wayland server; `spike-ffi` is a small probe of the C calls a real session needs.
Everything here was built and measured with Blood 0.0.20 in the shared dev VM
(NixOS, aarch64, 6 cores). Raw scripts are in `bench/compositor/`.

## Verdict

**Feasible for the CPU-only desktop, and not worth doing as one rewrite.** No
language wall was found on the path "dumb buffers, libinput, libseat, udev,
xkbcommon". The cost is not Blood; it is that Smithay's work has to be redone:
about 110,000 lines of Rust, of which scoot uses a large part, under 117,500
lines of scoot itself (264,000 with tests). The spike has 2,061 lines and
offers 8 globals; scoot documents about 40 protocols.

A GPU tier (GBM/EGL) needs a C shim, because Blood cannot call a function
pointer it is given.

## What works

- foot connects, maps a window, its text is in the PNG, and it takes typed keys
  (xkbcommon keymap over a sealed memfd, modifiers included).
- With the same input, the PNG equals Rust scoot's: 0 of 1,600,000 pixels differ
  (1600 x 1000, a full screen of text, no gaps, ring or pointer).
- wl_compositor, wl_subcompositor, wl_shm, wl_seat (keyboard only), wl_output,
  xdg_wm_base, plus zxdg_decoration_manager_v1 and wl_data_device_manager.
  foot refuses to start without the last one.
- Damage-limited drawing, 60 Hz frame pacing, no work when idle.

Layout: `state`, `surface`, `shell` and `request` are the protocol core, without
any I/O (descriptors are numbers, and those to close are listed). `paint` draws,
`sys` and `keys` are the C side, `server` is the poll loop.

    spike-compositor --socket wayland-9 --width 1600 --height 1000
    # then on stdin: type TEXT, shot FILE.png, stats, quit

## Truncated shared memory

Three ways, measured on one 6.4 MB frame (three rounds):

| Way | Time | Crash? |
| --- | --- | --- |
| `pread` into the frame | 1.13 to 1.16 ms | cannot |
| `memcpy` from a mapping | 0.24 to 0.35 ms | SIGBUS |
| the same, with a SIGBUS handler | as above, plus one 1-byte `pread` per drawn part | survives |

The server maps, with a handler written in Blood (`@c_fn(signal_safe: true)`): it
puts a zero page where the fault was, the copy ends, and one `pread` of the last
byte then tells whether the client cut its file. That client gets a protocol
error. `SPIKE_PREAD=1` selects `pread`, for comparison.

Two limits. The handler repairs any missing-page fault, not only one in a client's
pool; a real one must check the address. And only memory files are accepted as
pools, so shared memory backed by a disk file is refused, unlike in scoot.

## What is proven, and how

- **Model checks** (`pkg/verify`), each explored to the end: a window with two
  buffers (4,912 states), frame callbacks (1,234), a subsurface (2,150). Checked:
  no buffer is released while shown, none is released twice, counts match, every
  descriptor is closed once. By hand, once: two buffers with callbacks, 19,598
  states, to the end. Deeper subsurface models were only *bounded*: 150,000 states,
  depth 22 and 14, no violation. The runs by hand came before opaque regions were added.
- **Noise**: 1,500 random request sequences keep the core's books straight.
- **Damage**: 150 random scenes; redrawing any part gives the whole picture again.
- **Memory**: a warm frame, from requests to pixels, allocates nothing
  (`@budget(max_heap_allocs: 0)`). The socket side is not under that budget.
- **Real sockets**: cut pools, pipes as pools, garbage, half messages, descriptor
  floods, a client that never reads, 70 clients at once; no descriptor leaks.
- **Release build, with foot alive throughout** (`bench/compositor/hostile.py`): 40 clients
  that cut their pool, 300 of random bytes, 300 that died halfway, a descriptor
  flood, one that never reads. Server and foot lived; descriptors 8 before and 8
  after; RSS 19.4 MB before and 22.6 MB after (once; growth over time not studied).
- **Mutation**: 41 deliberate faults in 8 files. 12 were not caught at first; new
  tests catch 11 of them. The one left removes the bounds check in `Map.read`, which
  the core has already done, so only a failed `mmap` would show it.

24 tests, all passing. Not tested: a failing `mmap`, out of memory, days of use,
any client but foot and the test clients.

## Against Rust `scoot --headless`

Same foot, same output, turn about, 5 rounds of 300 updates at 50 a second. CPU is
the server's own, per commit. The VM was busy with other work, most in the later
rounds, so read these as ranges.

| | Blood | Blood, `pread` | Rust |
| --- | --- | --- | --- |
| Start to first connection (10 runs) | 4.5 to 8.2 ms | | 8.7 to 12.7 ms |
| One character changes | 64 to 76 us | 79 to 97 us | 1,419 to 1,795 us |
| The whole screen changes | 379 to 536 us | 1,425 to 2,086 us | 1,454 to 1,853 us |
| Idle CPU | 0 | 0 | 0 |
| Anonymous memory, with foot | 6.8 MB | 6.8 MB | 9.9 to 11.8 MB |
| PSS, with foot | 12.6 MB | 7.2 MB | 26.1 to 27.8 MB |
| Binary | 0.59 MB | | 11.4 MB |

**This flatters Blood.** Rust scoot does far more per frame and at start (about 40
protocols, IPC, config, pointer, animation). And headless Rust redraws the whole
output every time by design (`render.rs` passes buffer age 0 for headless and
nested), so the first row says nothing about `--tty`, which limits damage. The
6.8 MB is mostly the frame itself (6.4 MB).

## Compile times

2,061 lines and 983 of tests. The VM had a load of about 20 on 6 cores, so the
real times are too high; an earlier clean release build in a quieter VM took 9.7 s.

| | Real | CPU |
| --- | --- | --- |
| Clean release build | 15.0 and 23.7 s | 12.9 and 18.0 s |
| Clean dev build | 18.5 and 32.2 s | 13.6 and 18.8 s |
| Edit, then check | 1.9 to 2.0 s | 1.3 s |
| Edit, then release build | 2.0 to 2.4 s | 1.5 s |
| Edit, then dev build | 3.3 to 3.8 s | 2.2 to 2.3 s |
| Edit the core, then all tests | 3.8 to 4.6 s | 3.4 to 3.7 s |
| Nothing changed | 0.2 s | 0.1 s |

The first check after a test run took 28 s once. Rust's build was not timed here,
and nothing shows how these times grow to 100,000 lines.

## What the rest needs

*Ran* means `spike-ffi` or the spike did it. *Read* means checked in headers and in
Smithay's source, not run: the trial never opened `/dev/dri` or an input device.

| Need | From Blood | Checked |
| --- | --- | --- |
| Variadic `ioctl` | direct | ran (FIONREAD) |
| Structs with pointers inside | direct | ran (`sendmsg`, `recvmsg`) |
| Callbacks with user data | `@c_fn` + `@c_symbol`, in a `@repr(C)` struct | ran |
| libseat | enable and disable callbacks | ran, with its `noop` backend |
| libinput | open and close callbacks, then polling | ran, no device opened |
| xkbcommon | plain calls | ran |
| udev | plain calls | read (linked only) |
| DRM/KMS, dumb buffers | `ioctl` structs and `mmap` | read |
| GBM | plain calls | read |
| EGL, GLES | extensions come as function pointers: **C shim** | a call was refused |
| XWayland | X11 over a socket, no C; Smithay has 8,700 lines for it | read |

- Calling a `std.ffi.CFn` value fails to compile: "unsupported closure: a closure is
  second-class". The manifest can build C files (`c_sources`), so a shim is possible;
  it was not tried.
- `va_list` appears only in the log hooks of these libraries, which are optional.
- The probe may `provide` `std.Unsafe`, the compositor package was refused it; why is
  not known. Passing addresses as `u64` avoided the question.
- Some reads two fields deep in an indexed place fail with "BIR ownership rule
  BorrowedDef"; small helper functions avoid it.

## Differences from Rust scoot, all deliberate

No pointer or touch; popups are dismissed at once; the clipboard accepts and never
offers; columns share the width equally; buffer transforms are ignored; ARGB and
XRGB only; restacking a subsurface takes effect at once, not at the parent's commit;
destroying xdg_wm_base with live surfaces is not an error.

## If it goes on, in this order

1. Protocol code generated from the XML. The request table here is by hand, which
   does not scale to 40 protocols.
2. Headless scoot for computer use: pointer, popups, layer shell, IPC, screenshots.
   Useful alone, and testable against Rust pixel by pixel as here.
3. `scoot-core`'s layout, checked against the Rust one with the same inputs.
4. `--nested`, then `--tty` with dumb buffers: libseat, udev, libinput, KMS.
5. The remaining protocols, session lock and input methods with care.
6. XWayland. The GPU tier last, or never.

Stop after 2 if the numbers no longer hold.

## The three largest risks

1. **Smithay's behaviour, not its lines.** Years of client quirks, hotplug, VT switch
   and suspend fixes. A gap shows as a frozen session or lost work, on hardware that
   no headless test reaches.
2. **Everything is one process.** A trap in Blood ends the session and every client's
   work. Bounds and arithmetic are checked, so a mistake traps; the trial has shown
   no way to contain that.
3. **A young toolchain.** 0.0.20 refused valid-looking code in several places, and
   compile time and memory at 50 times this size are unknown.

## An accident during the trial

A model check without a state limit grew to about 12 GB, and the VM's kernel killed
it for lack of memory. The user's scoot, bar and sway were alive afterwards. Runs
after that had a 4 GB cap and the models a state limit; keep both.

## Found on the Rust side

`scoot --headless`, the mode for computer use, redraws the whole output for every
change: about 1.5 ms of CPU at 1600 x 1000 for one character. The frame is kept
between draws, so a real buffer age may be possible there. Not tried. No bug found.
