---
title: Remote desktop (VNC)
description: "Reach the session over VNC with wayvnc — the switch, the security model, and the lock rule."
url: /scoot/remote-desktop/
sidebar_label: "Remote desktop"
order: 10
---

Run scoot [headless](./backends.md#the-three-backends), attach
[wayvnc](https://github.com/any1/wayvnc) (0.9.0 or newer, for
`ext-image-copy-capture-v1`), and connect any VNC client. Capture comes
through [screen capture](./protocols.md#screen-capture-ext-image-copy-capture-v1);
pointer, clicks, scroll and typing come through the two virtual-input
globals below, which are **opt-in** (see the security model).

```sh
# One screen, with remote control switched on:
scoot --headless --outputs 1 --config ~/.config/scoot/config.toml
WAYLAND_DISPLAY=wayland-1 wayvnc -o headless 127.0.0.1 5900
```

with, in the config file:

```toml title="config.toml"
[virtual_input]
enabled = true
```

For keybindings over VNC too (a webtop, or scoot in a browser where the
remote user is the only user), add the second switch:

```toml title="config.toml"
[virtual_input]
enabled = true
binds = true
```

then restart the session (`scoot msg reload` refuses both keys with
"takes effect on restart"). Without `binds`, remote `Super` moves no
windows; with it, a remote chord runs the same bind the local keyboard
would. Keep `binds` off unless the remote user
owns the session (see the trust note below).

Then connect a viewer (`vncviewer 127.0.0.1:5900`, or macOS Screen Sharing
for the DES-auth fallback), or tunnel it over SSH and keep wayvnc on
localhost, which is its default. wayvnc captures one
output (`-o`; `-a` for all of them) at up to `--max-fps` (default 30), and
forwards pointer motion, five buttons, wheel scroll and keystrokes,
including its own keyboard layout (`wayvnc -k de` types German positions
correctly). An idle wayvnc costs nothing until the screen changes or the
pointer moves.

**The pointer shows up in the viewer without any flag.** wayvnc asks scoot
for the pointer's image through a [pointer cursor
session](./protocols.md#screen-capture-ext-image-copy-capture-v1) and sends
it to the viewer as a VNC cursor, whose shape follows the application.
Do not add wayvnc's `-r` (`--render-cursor`): it also paints the pointer
into the screen, so the viewer shows two.

| Field | Type | Default | Reload | Meaning |
|---|---|---|---|---|
| `[virtual_input] enabled` | bool | `false` | restart only | Offer the virtual-pointer (`zwlr_virtual_pointer_manager_v1`) and virtual-keyboard (`zwp_virtual_keyboard_manager_v1`) globals a remote-control tool like wayvnc needs to drive the session. Off unless asked: any same-uid client that binds them can type and click as the user, so with this off the globals are not advertised at all. |
| `[virtual_input] binds` | bool | `false` | restart only | Let virtual-keyboard keys run compositor keybindings, matched by translated seat keysym. Off unless asked: with this on, a client that can bind the virtual keyboard can also spawn programs through binds (a terminal, a launcher) — the same trust boundary as `enabled` above. Needs `enabled` to matter (no globals, no keys). |

What to know before pointing wayvnc at a session:

- **Off unless `[virtual_input] enabled`.** Until then the globals are not
  advertised, and wayvnc logs `Virtual Pointer protocol not supported by
  compositor` and refuses to start, except with `--disable-input` for a
  view-only session. scoot cannot tell a privileged client from any other
  (see the trust note at the top of [Protocols](./protocols.md)), so the
  switch is the whole gate. What it guards against is the network: wayvnc
  listens on TCP, and turning this on lets a remote machine drive the
  session.
- **Nothing virtual reaches the session while it is locked**: no motion,
  clicks, keys or binds, so a remote client can never type into the lock
  screen or unlock. Keys and buttons held when the lock engages are
  released first. The viewer still shows the lock screen.
- **Virtual keys type through the seat layout.** Each key is translated by
  keysym, so `z` on a German remote types `z` on a US seat. A keysym the
  seat layout has no key for (a German `ß` on a US seat) is dropped. With
  `binds` off, virtual keys go to the focused window like text, so remote
  `Super` moves no windows; manage windows locally or with `scoot msg` (see
  [Requests](../msg/requests.md#requests)).
- **With `binds`, a remote chord runs the seat's bind** for the same
  translated keysym, once: virtual holds never repeat, even with
  `repeat = true`.
- **Trust it like a local keyboard, because it is one.** Any same-uid
  client that can bind the virtual keyboard can type into any window; with
  `binds` on it can also spawn programs through binds. Turn `binds` on for a
  webtop or a session the remote user owns, and leave it off when a person
  sits at the machine and the remote is only helping.
- **Absolute motion maps onto the output wayvnc captures**, or across all
  outputs for a client that names none. Relative motion is unaccelerated. A
  remote wheel click scrolls exactly one detent.
- **A device that disappears releases what it held**, so a vanished remote
  cannot leave a key or button stuck. The same happens on a VT switch away.
- **Buttons past the fifth are dropped.** A malformed axis, or a key before
  any keymap, disconnects only the client that sent it.
- **No transient seats, no per-window capture.** wayvnc's
  `--transient-seat` and single-window modes are not supported; run it
  against an output (or `-a`).

Troubleshooting, by symptom:

- *wayvnc exits with `Virtual Pointer protocol not supported`*: the
  session runs with `[virtual_input]` off (or was not restarted after
  turning it on). Either switch it on and restart, or run wayvnc with
  `--disable-input` for view-only.
- *The viewer shows two pointers*: run wayvnc without `-r` (see above).
- *The viewer shows the screen but typing does nothing*: the session is
  locked (see above), or no window has keyboard focus; click one first.
- *The viewer shows the screen but keybindings do nothing*: `binds` is
  off (the default) or the session was not restarted after turning it on
  (a reload refuses `virtual_input.binds` with "takes effect on
  restart"). Set `enabled = true` and `binds = true`, then restart.
- *A key types the wrong character*: the seat layout (US, unless the
  session was started with another) has no key for that keysym; see the
  translation rule above. Keys present in both layouts are exact.
- *The pointer is in the wrong place on a multi-output session*: run
  wayvnc with `-o` naming the output being viewed, so its absolute motion
  maps onto that output.
