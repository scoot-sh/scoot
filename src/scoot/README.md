# scoot: the compositor

How it hangs together, and the life of a frame, a key and a lock: `../../docs/ARCHITECTURE.md`. What each file does is in its
first lines. This page is a map of them and what no single file says.

    blood build scoot.main --release -o /tmp/scoot
    /tmp/scoot --headless -- foot                 # no screen; `--socket FILE` for `scoot msg`
    /tmp/scoot --nested -- foot                   # a window in another compositor
    /tmp/scoot --headless --renderer gpu          # GL in place of the CPU, to the same pixels

`--tty` takes the machine's screen: first read `../../docs/HARDWARE.md`.

| About | Files |
|---|---|
| The wire | `crowd` (who is ready), `wire`, `protocol/` (made by `../scoot-protocols/make.sh`, never by hand), `globals`, `request` |
| Windows | `state`, `surface`, `buffer`, `window`, `popup`, `layer`, `stack`, `lists`, `icon`, `dialog`, `rules`; the layout is `scoot-core` |
| Hands | `remote` (the one way in), `grip`, `hands`, `bind`, `keys`, `seat`, `wheel`, `steps`, `haul`, `tether`, `gesture`, `touchpad`, `tablet`, `cursor`, `far` and `chart` (remote devices), `ime`, `pass` |
| The picture | `motion`, `travel`, `scene`, `plan`, `paint` (CPU), `glass` (GPU), `corner`, `shade`, `trim`, `art`, `wash`, `veil`, `flat` |
| Where it goes | `screen`, `nested*`, `host`, `offer`; `stage`, `tty`, `head`, `lane`, `feed`, `route`, `planes`, `monitor`, `swap`, `pace`, `connectors`, `drm*`, `seatd`, `devices` |
| Clients' GPUs | `dmabuf`, `dma`, `sync`, `timeline`, `importer`, `fences`, `loans`, `steer`, `trial` |
| The session | `guard`, `lock`, `locker`, `berth`, `relock`, `plight`, `sleep`, `logind`, `idle`, `power`; `clip*`, `drag`, `capture`, `portrait` and `sitter` (pictures of one window), `shoot`, `present`, `gamma`, `token*`, `outputs` |
| Settings | `settings*`, `options`, `reload`, `worn`, `change`, `dress`, `wallpaper`, `paper`, `handover` |
| The control socket | `desk`, `obey`, `translate`, `report`, `switcher`, `shortcut`, `toast`, `agent`, `lend` (input for one window), `xlend` and `obey_x` (for an X11 one); `record/` |
| X programs | `xlife`, `xserver`, `xwindow`, `xpick`, `xscale`; the window manager is `../scoot-xwm` |

## Which way a screen is fed

The log says which way is in use, and at the end how many frames went each way:

    scoot: renderer chosen requested=auto source=default tier=gpu reason=hardware-renderer driver=i915 gl_renderer=Mesa Intel...
    scoot: eDP-1 shows buffers that the GPU draws, layout 0x0100000000000002, the pointer on its own plane
    scoot: eDP-1 shows the client's own buffer, XR24 1920x1080 layout linear, the pointer on its own plane
    scoot: eDP-1 was given 5120 frames: 5087 that the GPU drew, 33 clients' own buffers, 0 from memory

- `auto` takes the CPU on cards that only show, in virtual machines and for software GPUs, as Rust does. Asking for a software
  GPU costs several times the processor and memory of the CPU's way.
- A client's own buffer is shown when it is all there is to see. One window that changes by itself may lie on a plane of its
  own when it is solid, straight and unscaled, without round corners and with nothing over it. Any doubt: it is drawn.
- What is refused falls one step: client's buffer, drawn buffer, the pointer into the picture, the next layout, memory.
  `EBUSY` and a lost seat teach nothing. An answer that never comes is given up after a second.
- "the pointer on its own plane, an overlay" is a controller without a cursor plane, such as Apple's. There the pointer is
  drawn in when less than 32 by 32 pixels of it would be on the screen: Apple's driver refuses such a change.
- "takes no buffers that the GPU draws" and "through memory from now on" say that it copies.
- The GPU's libraries are looked up when asked for. A second process loads them first and has two seconds, since one may
  never return from it.
- The shader does the CPU's integer arithmetic. A real driver may still round a blend otherwise.
- `pkg/gpu` is not used: it takes no dma-buf in and gives none out, and copies textures whole.

## What clients can count on

- **Shared memory that a client cuts short** ends that client: a handler for SIGBUS lays a zero page there, and a `pread` of
  the last byte tells. Only memory files are taken as pools.
- **A pool may have any size** that the protocol can say, since Xwayland makes one for a window of any size and all X
  programs go when it is cut off.
- **A picture not drawn yet waits**, all of its planes, with or without explicit sync, and only its own client waits. Without
  a GPU the CPU maps a dma-buf; YUV then shows as background. Captures into dma-bufs are refused.
- **A picture of one window** is drawn when somebody waits for it and the window has something new, on a canvas of its own
  (`easel_window`), in at most 4 ms of a turn but always at least one; the rest wait for the next turn. So a client with many
  sessions delays nobody else's frames.
- **A keymap from a client** is copied, never mapped: at most 512 KB, 64 included parts, a plain file on a local disk or in
  memory. At most 64 remote devices a client.
- An X server may have 4,096 timelines, and 512 commits that wait for a GPU (fewer where few files may be open); any other
  client 128 and 64, as with Rust.
- The regions of a client that have more than 32 steps have 16,384 together. Past that a region becomes its bounds, and no
  client is cut off for it. A surface shares the steps of the region it was given, so to give it one costs nothing, and
  the pointer finds its place among 8,000 steps in about 1 us. An X server takes 128 windows and 128 menus a client, and a copy
  waits 30 s for a silent partner; past that the X client is cut off, not the server.
- Xwayland starts with the first X program. After three early deaths it stays off.
- **Input for one X11 window** cannot go over Wayland: Xwayland gives keys to its focused window only. It goes through a second
  keyboard and pointer inside the X server (`scoot-xwm/hand`), a pair for each of up to six programs, made when first needed.
  XTEST on the user's own pair was tried for all windows and failed: keys got lost, and its menus took what the user typed. No
  pair is ever removed, as GTK 3 dies when a device goes that it has just grabbed.
- While a program holds one pointer the old way (core grabs: Tk, Motif, Xt), the X server tells it nothing of others
  (`IsInterferingGrab`). So in the program the user is in, clicks are played on the user's pointer and keys on the user's
  keyboard, its other windows take the wheel only, and what an open menu holds on the wrong pair is ended as the focus comes or goes. X can do that in one way only
  without removing a device: a key with the XKB action `Ungrab`, which ends all holds. It is asked first whether there is one.
- The server refuses a keymap with fewer types than the keys it replaces name, so `hand` fills them up to 64.

## Otherwise than Rust, on purpose

- A popup of an input method stands beside the caret, only while somebody types. Keys it gives back reach the application.
- `scoot msg subscribe` ends with 0 at the next event once nobody reads it any more; Rust's goes on for ever.
- `reload --wait-wallpaper` leaves the connection open. The log is `scoot: TEXT` on stderr; `RUST_LOG` chooses the levels.
- A window that is resized hears the next size when it has taken the last. States are told once.
- What comes under a resting pointer has it at once, as in Rust, also when a `wl_subsurface` goes without a commit. Inside
  another compositor the host's `enter` is no motion of the hand: hover starts with the first motion after it.
- Presentation times are the screen's own. SIGTERM ends it with 0 and leaves no socket, lock or folder.
- 76 dma-buf formats, not 57; rows that lie are refused, and so is what is no dma-buf.
- `_NET_ACTIVE_WINDOW` is written when the focus is given, names end after 512 bytes, and the X window manager is "scoot".

As in Rust: no touch screens, lids or `[input]` settings; `wlr-output-management` can be read, not changed; a drag's icon
is not drawn; after an unplug a screen that takes another connector keeps the old name.

## Without a screen of its own

`bench/card/standin/` is a pretended machine: a library in the places of libseat, libinput, libudev and the card's system
calls, and a program that plays them. It refuses what the kernel refuses, and the Rust scoot runs on it too.
`bench/card/vkms-room.sh` runs a compositor on `vkms`, a card that only the kernel pretends, away from the machine's own;
`vkms-see.py` reads the planes as another program would. `bench/card/vkms-session.py` plays one long session there with
Rust and with Blood, by CPU and GPU, and compares what programs are told, where windows are and what the card shows. Mesa opens `/dev/dri/card0` by itself when it finds no real GPU:
where somebody's session owns that card, run everything through `bench/no-card.sh`. The GPU's tests run only there, and pass
without doing anything elsewhere.
