---
title: Sound, brightness keys and the on-screen display
description: "PipeWire, the volume and brightness keys, and the on-screen display."
url: /desktop/sound/
sidebar_label: "Sound and brightness"
order: 8
---

Press a volume or brightness key and a toast shows the level, emerging
from the bar module that shows the same value and sliding back into it.
The profile runs PipeWire with WirePlumber, routes the volume, brightness
and mic-mute keys through small scripts that change the level and ask the
bar for that toast, and adds a helper for switching sinks.

```nix title="configuration.nix and home.nix"
programs.scoot.desktop = {
  enable = true;
  # No sound or OSD on this box (the keys still work, silently):
  # audio.enable = false;
  # A longer wob fallback hold (the bar's toast holds 1.6 s):
  # audio.osd.timeoutMs = 2500;
};
```

Volume keys step the default sink by 5%, mute toggles it, and mic-mute
toggles the default source. Brightness keys step every backlight by
the same amount and show the average. Past 100% the bar turns urgent;
muted, it is washed out. Media keys show nothing (the bar's media
module shows play state), and keyboard backlights are not bound.

With the bar running the level is a short popup from the module
(`volume` for the sink, `microphone` for the source, `brightness` for the
backlight): the shared surface's fill, radius and frame, the module's
value and track, a slide out of the module's edge and back after 1.6 s.
It takes no input and never enters the notification center. A second
change retargets the one popup and extends its hold. The toast shows on
the output whose bar the pointer is over (else the first bar): if the
source module is not placed on *that* output — including when it is
placed on another monitor — the popup enters from that bar's right end.
If no bar is running (or the request fails), scootnotify's corner toast
draws the same level -- the same surface as scoot's own confirmations, in
the look's colors, at the [`[toast]`](../scoot/configure.md#toasts) corner
and for its duration. With no toast surface, or that source turned off in
`[toast]`, the profile falls back to the wob OSD.

![The volume toast emerging from the volume module on the default Afterglow desktop](/images/audio-toast.png)

The wob fallback, drawn in the look's colors above fullscreen windows:

![The wob fallback OSD over a fullscreen terminal: it draws above the fullscreen window](/images/audio-osd-fullscreen.png)

Hidden, neither keeps a surface and both use no CPU. With no bar, each
step that reaches the corner toast spends a `scoot msg toast` child and a
`jq` check (about 13 ms on the dev VM, against about 4 ms for the check
alone); the bar's module toast stays in-process. The bar's `volume`,
`brightness`, `media` and `microphone` modules are the persistent
display. There are no audio effects and no per-app routing.

Changes apply on rebuild/switch, without logging out:

| Option | Type | Default | Meaning |
|---|---|---|---|
| `desktop.audio.enable` | bool | `true` with the profile | PipeWire with WirePlumber, the OSD fallback, and the keys routed through it |
| `desktop.audio.daemon` | enum (`"wob"`) | `"wob"` | the wob fallback program |
| `desktop.audio.osd.timeoutMs` | int (ms, at least 0) | `1500` | how long the wob fallback stays after the last step (the bar's toast holds 1.6 s) |
| `desktop.audio.osd.package` / `.dumpPackage` | package or null | wob / pipewire (null off Linux) | your own builds; null with the switch on fails evaluation |
| `desktop.theme.targets.osd.enable` | bool | `true` | theme the wob fallback from the look; `false` keeps its black and white |

Switch sinks (speakers, headphones, a Bluetooth headset) from a
terminal; the Bluetooth picker's *Audio output…* row runs the same
helper (see [WiFi and Bluetooth](./network.md)):

```sh
scoot-audio-sink list          # id plus name, one per line
scoot-audio-sink set 43        # by id, or by exact name
scoot-audio-sink cycle         # next after the current default, wrapping
```

`set` and `cycle` show the new sink's level as the same toast. The profile
does not tune speakers: Apple Silicon speaker setup stays yours.

With no audio hardware (a headless box, a VM), each key prints its
error and the session carries on.

## Troubleshooting

- *A volume or brightness key does nothing.* Check the control first:
  `wpctl get-volume @DEFAULT_AUDIO_SINK@`, `brightnessctl -c backlight
  -m -l`. Then the bind in `[binds]` of `~/.config/scoot/config.toml`;
  without a bar, `systemctl --user status scoot-osd` (a stopped unit
  makes every step say "no OSD running").
- *The level changes but nothing shows.* With a bar running, check that
  the module is placed (`scootbar msg layout`) and that `scootbar msg toast
  volume 49` succeeds. Without a bar, check that scootnotify runs
  (`scoot msg toast volume --value 49 --max 100` answers a `toast`, not a
  `warning`); with no toast surface, the wob OSD is not running: check the
  unit as above.
- *The wob bar never hides.* Something keeps feeding it, or the timeout is
  huge; the timeout is at the top of `~/.config/wob/wob.ini`.
- *`scoot-audio-sink list` is empty.* PipeWire has no sinks (a VM, or
  Bluetooth reconnecting).
- *Two bars stack.* Another OSD (wob, swayosd) runs beside this one:
  turn this one off (`audio.enable = false`) or uninstall the other.
- *The bar shows the wrong screen's brightness.* It shows the average
  across all backlights.
