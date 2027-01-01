---
title: Screenshots and screen sharing
description: "Portals for screen sharing in browsers and OBS, and screenshots into ~/Pictures."
url: /desktop/screenshots/
sidebar_label: "Screenshots and sharing"
order: 7
---

Share your screen in a Meet call, or screenshot a region into
`~/Pictures`. Both are on with the profile, through the standard
portals; Chrome, Meet, OBS and Telegram work with nothing extra.

```nix title="configuration.nix and home.nix"
programs.scoot.desktop = {
  enable = true;
  # Share without being asked which screen (kiosk: one fixed output):
  # capture.chooser = "none";
  # capture.outputName = "eDP-1";
  # No screenshots or sharing at all on this box:
  # capture.enable = false;
};
```

The profile installs `xdg-desktop-portal-wlr` (0.8.4 or later) for
screen sharing and screenshots, `xdg-desktop-portal-gtk` for the file
chooser and the rest, PipeWire, and `grim` and `slurp`. The portals
start on demand and run only while something asks.

| Press | Does | Lands |
|---|---|---|
| `Print` | screenshot every output | dated files in `~/Pictures` (`scoot-20261005-143022.png`) |
| `Shift+Print` | screenshot a picked region | dated file in `~/Pictures` |
| `Ctrl+Print` | screenshot a picked region | the clipboard |

A capture that lands shows a brief "Screenshot saved" (or "copied") toast
on a corner: a confirmation, not a notification, so it never enters the
notification center. Turn it off with [`[toast]`](../scoot/configure.md#toasts).

The binds never fire while the session is locked. The region picker
dims the screens and draws in the look's colors.

Before each cast, a menu asks which screen, from the keyboard, themed
from the look. `chooser = "slurp"` picks by clicking a screen instead,
and `chooser = "none"` casts `outputName` (a connector name such as
`"eDP-1"`, or any output when null) with no picker. Casts are capped
at 30 frames per second (`maxFps`; `0` lifts the cap).

![The output chooser over the session in afterglow: the launcher's dmenu list naming each output, on a dark panel with an amber field](/images/screencast-chooser.webp)

When the app asks for windows too, the menu lists them below the screens,
each by its title. A shared window is sent by itself, without what lies over
it. Many programs stop drawing while their window is on another workspace;
the call then keeps the last picture. `slurp` and `none` choose screens
only.

From an agent or a script, `scoot msg screenshot` captures an output
over the IPC socket with no portal or picker; see
[Screenshots](../msg/screenshots.md).

Changes apply on rebuild/switch, without logging out:

| Option | Type | Default | Meaning |
|---|---|---|---|
| `desktop.capture.enable` | bool | `true` with the profile | the portals, PipeWire, the tools, the chooser and the three binds |
| `desktop.capture.chooser` | enum (`"fuzzel"`, `"slurp"`, `"none"`) | `"fuzzel"` | the output picker before each cast: a menu, click a screen, or none |
| `desktop.capture.outputName` | string or null | `null` (any output) | the output `chooser = "none"` casts |
| `desktop.capture.maxFps` | int (at least 0) | `30` | most frames per second on a cast; `0` means no limit |
| `desktop.capture.grimPackage` / `.slurpPackage` / `.menuPackage` / `.wlClipboardPackage` | package or null | grim / slurp / scootlaunch / wl-clipboard (null off Linux) | your own builds; null with the switch on, grim below 1.5.0, or the wlr portal below 0.8.4 fail evaluation |
| `desktop.capture.portalWlrPackage` / `.portalGtkPackage` | package or null | xdg-desktop-portal-wlr / -gtk (NixOS side; null off Linux) | the portal backends; null with the switch on fails evaluation |
| `desktop.theme.targets.capture.enable` | bool | `true` | theme the chooser and the region picker from the look |
| `desktop.keys.binds.captureOutput.enable` / `.captureRegion.enable` / `.captureClipboard.enable` | bool | `true` | bind that screenshot (`false` leaves its key unbound) |

## Troubleshooting

- *Meet's share dialog offers nothing, or the request fails at once.*
  Check in order: the portals (`systemctl --user status
  xdg-desktop-portal xdg-desktop-portal-wlr`; the logs name a failed
  start), the session name (`echo $XDG_CURRENT_DESKTOP` prints
  `scoot`; a hand-started session needs `dbus-update-activation-environment
  --systemd WAYLAND_DISPLAY XDG_CURRENT_DESKTOP XDG_SESSION_TYPE`), and
  PipeWire (`wpctl status` lists sinks).
- *Chrome shares a black screen, or offers windows it cannot capture.*
  Chrome uses the portal only with `XDG_SESSION_TYPE=wayland` in its
  environment. A normal login sets it; a hand-started session needs the
  line above, and a Chrome started outside the session (over ssh, from
  another desktop) needs restarting from inside it.
- *The share shows the wrong screen, or never asks.* The chooser is
  `none`: set `chooser = "fuzzel"`. With two outputs, check scoot sees
  both (`scoot msg outputs`).
- *`Print` (or `Shift+Print`, `Ctrl+Print`) does nothing.* The binds
  need `capture.enable` and the keymap (both on with the profile). Try
  `grim -o eDP-1 /tmp/t.png` from a terminal to see grim's error.
- *The call's window list is empty.* Expected: share a screen.
- *A screenshot taken while locked shows the lock, not the desktop.*
  Expected: while locked, only the lock screen is drawn.
- *Two portal configs fight.* The per-user
  `~/.config/xdg-desktop-portal/scoot-portals.conf` beats the system's
  `/etc/xdg/xdg-desktop-portal/scoot-portals.conf`; both come from the
  profile. Don't add hand-written files beside them.
- *`kunifiedpush-distributor` runs in the session.* Plasma 6 installs
  it, not this profile. If this box also runs Plasma, `systemctl --user
  mask kunifiedpush-distributor.service` stops it in every session of
  that user (`unmask` restores it).
