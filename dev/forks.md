# Dependency forks

scoot carries small fixes to its dependencies as **forks under the
`scoot-sh` GitHub org**, pinned by exact commit. Nothing is sent upstream
from this project: whether and when a fix is offered upstream is the
maintainer's decision, made later, per fork. Every fork added, changed or
dropped updates this file in the same PR.

Each fork is **one upstream commit plus the fewest possible commits on
top**, so it stays easy to review, rebase and drop.

**A fork is the last resort.** Every carried commit has an "alternatives
considered" entry below: the scoot-side routes weighed (a handler or
wrapper in scoot, an in-tree copy of the module, a workaround at another
layer), each with why it failed, checked against the pinned fork's source.
An entry without it is incomplete, and "the fork was simpler" is not a
reason.

| Fork | Upstream | Based on | Pinned in scoot | Why |
| --- | --- | --- | --- | --- |
| [`scoot-sh/smithay`](https://github.com/scoot-sh/smithay/tree/scoot/cursor-dmabuf-storage) | [Smithay/smithay](https://github.com/Smithay/smithay) | `0ff00983` (master, 2026-09-09) | `crates/scoot/Cargo.toml` rev `b65cbc5f` | a syncobj leak, XWayland selection and drag-and-drop bounds and correctness, a pixman edge bug, buffer scale without a new buffer, an XSETTINGS flush, cursor scanout from a compositor-owned dma-buf, a panic on seat loss, and a shared keymap file offset |
| [`scoot-sh/wayland-rs`](https://github.com/scoot-sh/wayland-rs/tree/scoot/bounded-dispatch) | [Smithay/wayland-rs](https://github.com/Smithay/wayland-rs) | `72f7fe0d` (wayland-backend 0.3.17, `v0.31.x`) | root `Cargo.toml` `[patch.crates-io]` rev `2e85192e` | one idle client could fill scoot's fd table with unclaimed received fds and shed every newcomer, `scoot msg` included; one client writing without pause could stop scoot serving every other client, input and timer |

## `scoot-sh/smithay`

**Branch:** `scoot/cursor-dmabuf-storage`, twenty-eight commits on
`0ff00983`, tip `b65cbc5f` pinned. Older branches
(`scoot/syncobj-timeline-drop`, `scoot/xwayland-selection-dnd`,
`scoot/buffer-scale-without-new-buffer`) are kept as they were; nothing
pins them.

### The commits

Test paths are under `crates/scoot/src/compositor/`.

| Commit | What it fixes | What fails without it |
| --- | --- | --- |
| `43f50eb2` | A `Drop` for the imported syncobj timeline: every explicit-sync timeline import leaked a kernel syncobj handle until scoot exited (~24 MB/s of unaccounted slab from a looping client). | its measurement in [YAC-885](https://linear.app/yackey-labs/issue/YAC-885); no in-suite test |
| `35c335e0` | Pace incoming INCR transfers on the write: a prompt owner's next chunk was deleted unread, so a 2 MiB X selection pasted into Wayland as exactly 65536 bytes. | `xwayland/tests/clipboard.rs` and `dnd.rs`, for this and every selection commit through `5b575329` |
| `b6bcc47d` | A blocking pipe for the Wayland source: a client writing with blocking `write(2)` got `EAGAIN` once the pipe filled. | as above |
| `f864d843` | Backpressure on outgoing INCR: a requestor that never took a chunk made scoot buffer the whole source (64 MiB measured). Reading now pauses at two chunks. | as above |
| `a1ef7fe7` | `X11Wm::selection_owner`, so scoot serves a paste only from the owner its gate accepted. | as above |
| `853d305f` | `XwmHandler::allow_drag`, so scoot applies its drag serial check to X clients taking `XdndSelection`. Defaults to allow. | as above |
| `4aca6ef5` | Bound transfers waiting on an X owner: a silent owner leaked an fd and a window per read. Over 8 in flight is refused. | as above |
| `0d281abf` | Flush a new Wayland selection to the X server, so `xclip -o` right after `wl-copy` reads the new owner. | as above (a race: failed 5 of 6 runs without it) |
| `567ac2cc` | `X11Wm::selection_generation`: `SetSelectionOwner` accepts any window id, so comparing owner windows missed a client taking the clipboard under the approved owner's window. | as above |
| `9cc46d1a` | Stream incoming properties 64 KiB at a time: the non-deleting read re-read the whole property on every append (16 × 1 MiB: RSS 30.6 → 303.5 MB). | as above |
| `3c53776f` | Bound the transfers X clients open out of a selection: 4 per client, 16 per selection. | as above |
| `53aafc36` | Drop transfers that will not finish: a closed reader, 30 s idle (`set_selection_transfer_timeout`), or a paste stalled on a previous owner past 1 s. | as above |
| `0d553527` | Sweep on a 1 s timer while transfers are in flight, so a paste from a killed owner ends about a second after it stalls. | as above |
| `5b575329` | Each owner client gets a share (4 of the 8) of the transfers under way, so one trickling owner can't starve another's paste. | as above |
| `74edbf32` | Clamp the pixman source image to its edge when scaling (`Repeat::Pad`): every upscaled surface faded to a semi-transparent 1-px border under the default renderer. GLES already uses `CLAMP_TO_EDGE`. | `pixman_upscale/tests.rs` ([YAC-868](https://linear.app/yackey-labs/issue/YAC-868)) |
| `6e6fe896` | Flush the XDND proxy's remap when a drag leaves an X window: an X drag that crossed an X window could not drop on a Wayland one. | `xwayland/tests/drop.rs` ([YAC-935](https://linear.app/yackey-labs/issue/YAC-935)) |
| `7388af13` | Tell a Wayland source about a drop onto X once, and only if it happened (it heard `dnd_drop_performed` twice, or performed and then cancelled). | `xwayland/tests/drop_end.rs` |
| `9515d7e5` | End an XDND offer whose target is gone or never finishes: such a target stopped every later X drag until scoot restarted. | `drop_end.rs` |
| `d3a4cd73` | Only a drag `allow_drag` accepts gives up a pending drop onto X; before, any X client could end a drop in flight and keep the selection. Narrows `9515d7e5`. | `drop_end.rs`'s `a_rough_x_client_cannot_end_a_pending_drop` |
| `b1ac3ca7` | An X drag enters another client's X window without waiting for mime types, through a defaulted `DndFocus::enter_needs_metadata` in Smithay's generic `input/dnd`: GTK and Qt drags released on their first motion onto another X app dropped nothing. | `xwayland/tests/first_motion.rs` ([YAC-949](https://linear.app/yackey-labs/issue/YAC-949)); scoot does not compile without the method |
| `7e18b661` | Remap the proxy only once the drag has left every X window: a window mapped again under a drag got the proxy over it. Fixes fork-only code from `b1ac3ca7`. | `first_motion.rs`'s `an_x_drag_over_a_window_that_remaps_keeps_the_proxy_away` |
| `b16cd6a2` | Wait for types only over the window the drag started on: a quick drag between two windows of a single-instance X app dropped nothing. | `first_motion.rs`'s `an_x_drags_first_motion_onto_its_own_clients_other_window_finds_that_window` ([YAC-940](https://linear.app/yackey-labs/issue/YAC-940)) |
| `fcf6f314` | `X11Surface::set_commits_allowed`. Written for [YAC-939](https://linear.app/yackey-labs/issue/YAC-939), measured not to help, unused. **Drop at the next rebase.** | nothing |
| `e7130254` | Apply a commit's cached buffer scale and transform on every commit that has a buffer: a scale-only commit kept rendering at the old scale. | `output_scale/tests/`'s `a_scale_only_commit_rescales_the_surface` ([YAC-559](https://linear.app/yackey-labs/issue/YAC-559)) |
| `035d447c` | Flush XSETTINGS writes: an X app started right after XWayland was ready could read no scale and draw at half size. | `xwayland/tests/scale.rs`, intermittently (2 runs in 20 without it) |
| `7ab72d53` | `UnderlyingStorage::Dmabuf`, so the DRM compositor can scan out a compositor-owned dma-buf element: scoot's drawn cursor could never ride an overlay plane, so on a CRTC with no cursor plane (Apple's DCP) a visible pointer made every fullscreen frame composite (`Asahi.md` Test 17). | scoot does not compile without the variant |
| `fdf424d` | Return `Error::ConnectionLost` instead of panicking when the seat daemon is gone (seatd killed, logind restarted), so the session shuts down cleanly. libseat offers no reconnect. | no in-suite test (it needs a live seatd and a VT); the recorded live repro panics with exit 101 without it |
| `b65cbc5f` | Hand each `wl_keyboard.keymap` send an independent file description: every client shared one, and the first `read()` moved the shared offset to the end, so a second client read an empty keymap. | `input/keymap_fd.rs` |

### Alternatives considered

Checked against the pinned rev's source
(`~/.cargo/git/checkouts/smithay-*/b65cbc5f`) and scoot's code
([YAC-639](https://linear.app/yackey-labs/issue/YAC-639),
[YAC-640](https://linear.app/yackey-labs/issue/YAC-640)).

- **syncobj `Drop` (`43f50eb2`).** Destroying the handle from scoot: it is
  a private field of a private struct
  (`src/wayland/drm_syncobj/sync_point.rs`), so scoot cannot name it, and
  guessing risks a live handle. Rotating the import device: Smithay drops
  destroyed timelines from `known_timelines`, so in-flight points could
  never signal. Capping imports per connection: kills legitimate
  long-lived Vulkan clients.
- **XWayland selection transfers and hooks (`35c335e0`..`5b575329`).** A
  wrapper tracking the same state from events scoot sees: `new_selection`
  fires only once an owner answers `TARGETS`, so a silent owner is
  invisible, and owner-window comparison is forgeable. Bounds enforced from
  scoot's `XwmHandler`: pending transfers hold their fd and window inside
  the XWM's event loop and never reach scoot's code, and `X11Wm.conn` is
  private, so scoot cannot even flush. An in-tree copy of the selection
  path: ~700 lines coupled to the XWM's calloop and x11rb wiring, with no
  hook site to attach to. The four hooks (`selection_owner`,
  `selection_generation`, `allow_drag`, the timeout setter) are the
  minimal surface scoot's gates build on.
- **XDND (`6e6fe896`, `7388af13`, `9515d7e5`, `d3a4cd73`, `b1ac3ca7`,
  `7e18b661`, `b16cd6a2`).** Flushing the proxy remap from scoot: it sits in
  the XWM's buffered connection, and a second X connection cannot flush
  it. Ending offers from scoot's `DndFocus` side: offer state never
  surfaces in a callback. Enter ordering from scoot's focus impl: the
  delay-until-types lives inside `DnDGrab::update_focus`
  (`src/input/dnd/grab.rs`), and the `DndFocus` trait offers no hook, so
  the defaulted `enter_needs_metadata` is the smallest seam. An in-tree copy
  of `xwm/dnd.rs`: 1222 lines.
- **pixman `Repeat::Pad` (`74edbf32`).** A custom render element,
  pre-padding or nearest filtering: the flags are set inside
  `PixmanFrame::render_texture_from_to` with no parameter, so any
  scoot-side route reimplements texture upload for every upscaled surface
  on the pixman hot path, against a 6-line fork.
- **Buffer scale (`e7130254`).** Re-attaching on a scale change fixes only
  scoot's own clients (scootbg does it), and forcing re-attaches would be
  client-visible protocol churn. A scoot commit handler applying the scale:
  the cached values are `pub(crate)`.
- **XSETTINGS flush (`035d447c`).** Environment variables: `GDK_SCALE` pins
  GTK against the live setting and `QT_SCALE_FACTOR` double-scales Qt on
  Wayland. `Xft.dpi`: the window manager can't write the root
  `RESOURCE_MANAGER`, and a second X connection can block on its own server
  ([YAC-941](https://linear.app/yackey-labs/issue/YAC-941)). Flushing from
  scoot: `XSettings::update` is `pub(super)` and the connection is the
  XWM's.
- **Dma-buf scanout (`7ab72d53`).** Minting a `wl_buffer` with `Dmabuf` data
  for an in-process client on a socketpair: it works by inventing a Wayland
  connection the scanout path then depends on, needs a drain for the
  `wl_buffer.release` sent into it, and would hang the cursor's plane on a
  client entry any disconnect path could end. A scoot-side exporter wrapper:
  `Memory` storage never reaches the exporter, and `ScanoutBuffer` and the
  framebuffer cache key are private and refuse it. An in-tree copy of
  `DrmCompositor`: 4,400 lines to change three match arms. Hiding the
  pointer (`[appearance] cursor_hide_after_ms`) is kept where no overlay is
  free, but helps only once the pointer sits still.
- **Seat loss (`fdf424d`).** A scoot handler: the panic fires inside
  `process_events` before scoot's callback runs, and `SessionEvent` has no
  seat-lost variant. A `catch_unwind` wrapper, tried live: the shutdown was
  clean, but the panic hook still printed the panic, it could not cover the
  `register` sites, and it would turn every future panic in that source
  into a silent shutdown. Polling the seat's health: `is_active` is a cached
  flag, and nothing orders scoot's check before Smithay's next dispatch.
  An in-tree copy of the session module: ~300 lines to fix three call
  sites.
- **Keymap description (`b65cbc5f`).** Seeking on the client side (scootui's
  `read_keymap_bytes` does): every other `read()`-based client stays broken.
  Rewinding or duplicating the sealed fd from scoot: `KeymapFile`,
  `new_kbd` and `send_keymap` are `pub(crate)`, and scoot gets no hook for
  new keyboards. Reopening fds at the wayland-backend layer: changes offset
  semantics for every protocol, shm pools included.

### Upstream and dropping it

- **Upstream status:** at the last checks (2026-09-25 to 2026-10-07, master
  up to `19c16d3e`), upstream had none of these fixes; the narrowing
  commits (`d3a4cd73`, `7e18b661`, `b16cd6a2`) fix fork-only code. No issue
  or PR exists, and nothing has been filed from here.
- **Upstream policy, for the maintainer's decision:** Smithay's `AI.md` asks
  contributors to disclose AI-generated code, discourages it, and asks for
  human-written issue and PR text; its `DCO.md` requires the contributor's
  own certification.
- **Drop the fork when** an upstream rev carries equivalents of every
  commit, or scoot stops needing one
  ([YAC-449](https://linear.app/yackey-labs/issue/YAC-449)).
- **At the next rebase**, also drop the `ImportDma` import in
  `drm/compositor/mod.rs` that only pixman builds use, rather than carrying
  a commit for a warning.

## `scoot-sh/wayland-rs`

**Branch:** `scoot/bounded-dispatch`, tip `2e85192e` pinned:
`a39311b8` disconnects a client leaving too many received fds unclaimed,
`70f81e00` sizes the cap at one eighth of the soft `RLIMIT_NOFILE`,
clamped to 128..=1024, and `2e85192e` adds a bounded dispatch (below).
`scoot/server-fd-queue-cap-adaptive` (tip `70f81e00`) and the older
`scoot/server-fd-queue-cap` (a fixed 128) are kept as they were; nothing
pins them.

**Why the cap is adaptive:** the check runs before each read, so it counts
fds a client sent ahead of the requests that claim them, and well-behaved
clients get that far ahead (a flush with more than 28 fds sends them 28 per
`sendmsg`; a stock libwayland client behind a stalled compositor reached 140
under the fixed cap). 1024 is libwayland-server's own bound. scoot raises
its soft limit at startup to min(hard limit, 65536)
(`crates/scoot/src/compositor/nofile.rs`), so the cap is 1024 wherever the
hard limit is 8192 or more; at a hard limit of 1024 (a container) it stays
128 and the startup log says so.

**How it is pinned:** a `[patch.crates-io]` entry in the root `Cargo.toml`,
because Smithay, `wayland-server` and `wayland-client` all depend on
`wayland-backend` from crates.io. `wayland-sys` moves with it,
byte-identical to 0.3.17. One `flake.nix` `outputHashes` entry,
`wayland-backend-0.3.17`, covers both.

**What fails without it:**
`crates/scoot/src/compositor/fd_pressure/tests/backend_queue.rs` pins the
cap against the real backend; `backend_queue_client.rs` pins the legitimate
shapes (the backpressure case served at the cap, a Rust client's one-flush
batch of 1036).

**Alternatives considered**
([YAC-914](https://linear.app/yackey-labs/issue/YAC-914)): per-client
attribution in scoot (the queued fds never reach scoot's code, so no
scoot-side cap can see them); a kill heuristic (the holder's counted
creations stay under grace, so pressure never picks it); a socket proxy
(ruled out in YAC-914; this file never recorded why). The queue is a
private field of the backend's `BufferedSocket`
(`wayland-backend/src/rs/socket.rs`), so only the backend can bound it.

**Upstream status (last checked 2026-09-24):** unbounded in 0.3.17 and on
master. No issue or PR exists; nothing filed from here. **Drop the fork
when** a released wayland-backend bounds the queue.

### The bounded dispatch (`2e85192e`)

**What it fixes:** `Backend::dispatch_all_clients` reads a client's socket
until it is empty and polls again until no client is ready
(`rs/server_impl/common_poll.rs`, `dispatch_all_clients` and
`dispatch_events_for` at `70f81e00`), so one client writing requests
without pause kept it from returning: scoot served no other client, input
or timer until that client stopped. The commit adds
`Backend::dispatch_all_clients_bounded`: one `epoll::wait` pass, each ready
client's socket read at most once (every complete request read is
dispatched), the event buffer on the stack. What is left unread stays in
the socket, so the backend's poll fd stays readable and scoot's
level-triggered display source runs again on the next loop iteration,
after the other sources. Opt-in: the existing methods behave as before;
`Client::next_request` gained a parameter that they pass as `None` (read
as often as needed, the old behaviour). The system backend's
`dispatch_all_clients_bounded` is `dispatch_all_clients`, since libwayland
already reads each client once per dispatch. scoot calls it from the
display source in `crates/scoot/src/compositor/state.rs`.

**What fails without it:** `crates/scoot/src/compositor/dispatch_fairness/tests.rs`
(a well-behaved client waited 3.996 s for one reply beside a 4 s flood); the
fork's own `wayland-backend/tests/server_bounded_dispatch.rs` pins the
one-read bound, the order and the return under a flood.

**Alternatives considered**
([YAC-1366](https://linear.app/yackey-labs/issue/YAC-1366)), checked against
the pinned rev, wayland-server 0.31.14 and Linux 6.18's `net/unix/af_unix.c`:

- **Dispatch each client on its own**
  (`Display::backend().dispatch_single_client`): it runs the same
  `dispatch_events_for`, which loops on `next_request` until `WouldBlock`,
  and `next_request` (`rs/server_impl/client.rs`) reads the socket again
  whenever no whole request is buffered. It removes the outer loop, not
  the inner one.
- **Stop the loop from a request handler:** the loop ends only on
  `WouldBlock`, an error or a killed client (`next_request` returns `EPIPE`
  for a killed one), so the only lever is disconnecting the client, which
  loses its work; the maintainer chose to slow a flooder, not drop it.
  wayland-server has no per-request hook either (each interface's
  `Dispatch` is separate), and a watchdog thread can't tell which client
  is being dispatched.
- **Throttle the socket:** `SO_RCVLOWAT` can't make a read with data
  queued fail: `unix_stream_read_generic` returns what it copied
  (`return copied ? : err`) and only an empty queue gives `EAGAIN`.
  `SO_RCVBUF` isn't read for unix stream sockets (`af_unix.c` never reads
  `sk_rcvbuf`); a sender is limited by its own `sk_sndbuf`, so the
  flooder refills as fast as scoot drains.
- **Relay each client through a socketpair scoot reads with a budget:**
  `SO_PEERCRED` would name scoot instead of the client, every byte would be
  copied twice, each client would cost two more fds, and received fds
  would have to be relayed with `SCM_RIGHTS` on the hot path.

**Upstream status (checked 2026-12-18):** the loop is unbounded in 0.3.17
and at this fork's base. Nothing filed from here. **Drop the commit when**
a released wayland-backend bounds a dispatch.

**A candidate, not carried:** scoot caps each client's outgoing buffer at
1 MiB through the public `DisplayHandle::set_default_max_buffer_size`
(`crates/scoot/src/compositor/client_buffer.rs`). The backend's
`BufferedSocket::flush` `copy_within`s the unwritten rest of the buffer to
its start, so a slow reader near the cap costs up to ~1 MiB of `memcpy` per
flush while it lags. Nothing has measured this as a problem; if it becomes
one, a ring buffer for `out_data` is the fork change, with the measurement
recorded here.

## Maintaining a fork

- Rebase the carried commits onto the new upstream base before any
  dependency bump, and update this file and the pin together.
- Verify claims about a forked dependency against **the fork rev's
  source**, not upstream knowledge.
- A Nix build pins git dependencies by hash (`flake.nix`
  `cargoLock.outputHashes`). Update the hash with the rev.
- The packaging page (`site/src/content/docs/reference/packaging.md`)
  names each fork's rev and branch in its forks table and its
  `.cargo/config.toml` example. Update both with the pin;
  `scripts/check-repo-rules` fails until they agree.
