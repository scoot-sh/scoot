# X11 programs in the compositor

`blood/scoot` runs X11 programs through Xwayland, with a window manager of its own that
speaks the X protocol on the socket: no libxcb, no C. Off by default, as in Rust.

    scoot --xwayland                    # or: [xwayland] enabled = true

| Files | What | I/O |
| --- | --- | --- |
| `scoot-xwm/`: `wire`, `atoms`, `window`, `facts`, `wm` | the X protocol, as far as it is needed; what a window says of itself; frames, states, focus, stacking | none: bytes in, bytes and news out |
| `scoot-xwm/`: `pick`, `dnd` | clipboard and primary selection both ways, INCR included; drags both ways | none |
| `scoot/xlife` | when the X server is started, given up and started again | none |
| `scoot/xwindow`, `xpick`, `xscale` | X windows in the layout, the seat, the stack and the clipboard; one scale for all of X | none |
| `scoot/xserver` | sockets, lock files, the process | all of it |

3,770 lines, and 2,550 of tests. The Rust side is 3,850 lines on top of Smithay's X11 code.

Xwayland starts with the first X program. Until then X costs two listening sockets.
A server that dies is started again by the next program; after three early deaths it stays off.

## What is proven, and how

- **Against Rust, with real programs** (`bench/xwayland-compare.sh`: xeyes, xterm, GTK, xclip, and
  `xwayland-client.py` for odd cases): 49 of 49 pictures and answers of windows, dialogs,
  menus, states, resizes and stacking are the same, 15 of 15 of copies and drags (REST).
  The control is Rust against itself.
- **Every order of events** (`order_tests`): a small X server (`toy`) that takes the very bytes
  the window manager writes. Every order of five acts on one window (31,997 states) and of
  four on two (23,138). All agree on what is shown, framed and in focus.
- **The compositor between two servers** (`xwindow_tests`): that toy and a Wayland client that
  plays Xwayland, 400 random runs of 60 steps, at three scales. After each, the X
  server, the layout, the keyboard and the picture say the same; then the server dies at
  whatever point that is, and nothing of X is left.
- **The life of the server** (`xlife_tests`): the whole model, proved.
- **Lies**: random bytes for a greeting and random answers can end the window manager only.
- **A hostile server or client** (`bench/xwayland-faults.sh`): FAULTS
- **Under the lock** no X window is drawn, and no key or button reached one (0, as in Rust).
- **No memory** for a pointer over an X window, a turn with nothing new, or moving
  windows and menus (`@budget`).
- **Planted bugs**: 50 (`xwayland-bugs.txt`, `xwm-bugs.txt`, with `compositor-plant.sh`).
  **At first 21 went unnoticed.** New tests notice 16; the other five were checks that could not
  matter, and are gone from the code, with new bugs in their place. Now each of the 50 is
  noticed. TESTS

### When X misbehaves

| | Rust | Blood |
| --- | --- | --- |
| X server stops answering (frozen, or never greets) | **the whole desktop stops** | goes on; a server that never greets is given up after 10 s |
| X server announces an answer of gigabytes | **the compositor ends** (it asks for 15 GB) | that connection is closed |
| X server lies in later answers | **stops answering** in the one case played before the machine was needed | goes on, 6 of 6 |
| A client opens 600 menus: slowest answer to `scoot msg` | 8.9 s | 3 to 8 ms |
| A client opens 400 windows | 1.5 s; xeyes is no longer in the list | 3 to 8 ms; xeyes stays |
| X server is killed | no X until scoot is started again | the next program starts another |
| Xwayland ends at once | goes on, but a core stays busy (198 ticks in 2 s) | goes on, 0 ticks |

In each of these a Wayland terminal lives on in Blood, and is answered in 3 to 8 ms (33 ms
at most, on a loaded machine).

**Not proven:** nothing ran on a real screen. Several outputs with X windows were tested
in Blood alone, not beside Rust. No game or browser was tried.

## What it costs

COSTS

## What Blood made different

- **One description of a window's standing** (`Stand`: read, granted, framed with its frame,
  loose), where Rust has flags in three places. A frame cannot exist without a window.
- **No waiting for X, anywhere.** Requests go out and answers come back as events, each
  matched to what it was asked for. Smithay asks and waits, which is why a frozen server stops
  the Rust desktop.
- **The window manager is a function of bytes.** It runs under test without a server, a
  socket or a clock, so every order of events can be played. That found most of the bugs.
- **The server's life is an enum** (`Shut`, `Asleep`, `Starting`, `Greeting`, `Up`) with its
  start time inside. It replaced four fields that could disagree.
- **Limits are part of the types' owners**: 128 windows and 128 menus a client, 64 types, 30 s
  for a silent partner in a copy. Past them the X client is cut off, not the X server.
- **Who a program is comes from the X server** (XRes), not from a property that any
  client can write. Tokens and focus go by that.
- **Smithay's and Rust's structure that is gone**: the event thread, GrabServer, reparenting of
  refused windows, `_XWAYLAND_ALLOW_COMMITS`.

## Still shaped like Rust, or missing

- What a user sees follows Rust's rules one by one: focus tokens and their 30 s, the scale
  modes, the messages.
- Descriptors of copies are plain numbers, closed through a list, not linear values.
- `xwindow` changes `World` in place. Its steps are pure, but not "event in, decisions out".
- `wm.blood` (745 lines) should be two files.
- X window icons are not shown, as in Rust.
- Nothing yet for `--tty`: it was not tried there.

### Differences on purpose

- The window manager is called "scoot", not "Smithay X WM".
- `_NET_ACTIVE_WINDOW` is written when the focus is given. A frame is shown at its first size.
- Unknown `_NET_WM_STATE` atoms go when the states are written. Names end after 512 bytes
  (Rust: 4000).
- Pressing Shift, an X client sees `state` 0 (Rust: 1), as on an X server.
- A window's pid is known where Rust says none (xeyes).
- Some windows hear of their place (ConfigureNotify) where Rust says nothing.

## Bugs found in Rust

1. **A frozen or silent X server stops the whole compositor** until it is killed.
2. **An X server can end the compositor** by announcing an answer of 15 GB. Both need a
   broken or hostile Xwayland, not only a hostile client.
3. A client with 400 windows or 600 menus holds up everybody for seconds.
4. When Xwayland exits at once, a core stays busy.
5. `_NET_CLIENT_LIST_STACKING` lists each window twice.
6. The types offered to X list `TEXT` three times and `UTF8_STRING` twice.
7. A window with `_GTK_FRAME_EXTENTS` is given the tile's size without its shadow. Copied here.
8. X errors are logged for windows that are gone.
