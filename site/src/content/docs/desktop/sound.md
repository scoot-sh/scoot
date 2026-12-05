---
title: Sound, brightness keys and the on-screen display
description: "PipeWire, the volume and brightness keys, and the on-screen display."
---

Press a volume or brightness key and a bar shows the level. The
profile runs PipeWire with WirePlumber, routes the volume, brightness
and mic-mute keys through small scripts that change the level and show
the on-screen display (OSD), and adds a helper for switching sinks.

```nix title="configuration.nix and home.nix"
programs.scoot.desktop = {
  enable = true;
  # No sound or OSD on this box (the keys still work, silently):
  # audio.enable = false;
  # A longer on-screen hold (default 1.5 s):
  # audio.osd.timeoutMs = 2500;
};
```

Volume keys step the default sink by 5%, mute toggles it, and mic-mute
toggles the default source. Brightness keys step every backlight by
the same amount and show the average. Past 100% the bar turns urgent;
muted, it is washed out. Media keys show nothing (the bar's media
module shows play state), and keyboard backlights are not bound.

The OSD is wob, drawn in the look's colors above fullscreen windows:

![The volume OSD over a fullscreen terminal: the bar draws above the fullscreen window](../../../assets/audio-osd-fullscreen.png)

Hidden, it keeps no surface and uses no CPU. The bar's `volume`,
`brightness`, `media` and `microphone` modules are the persistent
display. There are no audio effects and no per-app routing.

Changes apply on rebuild/switch, without logging out:

| Option | Type | Default | Meaning |
|---|---|---|---|
| `desktop.audio.enable` | bool | `true` with the profile | PipeWire with WirePlumber, the OSD, and the keys routed through it |
| `desktop.audio.daemon` | enum (`"wob"`) | `"wob"` | the OSD program |
| `desktop.audio.osd.timeoutMs` | int (ms, at least 0) | `1500` | how long the OSD stays after the last step |
| `desktop.audio.osd.package` / `.dumpPackage` | package or null | wob / pipewire (null off Linux) | your own builds; null with the switch on fails evaluation |
| `desktop.theme.targets.osd.enable` | bool | `true` | theme the OSD from the look; `false` keeps wob's black and white |

Switch sinks (speakers, headphones, a Bluetooth headset) from a
terminal; the Bluetooth picker's *Audio output…* row runs the same
helper (see [WiFi and Bluetooth](./network.md)):

```sh
scoot-audio-sink list          # id plus name, one per line
scoot-audio-sink set 43        # by id, or by exact name
scoot-audio-sink cycle         # next after the current default, wrapping
```

`set` and `cycle` show the new sink's level on the OSD. The profile
does not tune speakers: Apple Silicon speaker setup stays yours.

With no audio hardware (a headless box, a VM), each key prints its
error and the session carries on.

## Troubleshooting

- *A volume or brightness key does nothing.* Check the control first:
  `wpctl get-volume @DEFAULT_AUDIO_SINK@`, `brightnessctl -c backlight
  -m -l`. Then `systemctl --user status scoot-osd` (a stopped unit
  makes every step say "no OSD running"), then the bind in `[binds]`
  of `~/.config/scoot/config.toml`.
- *The level changes but no bar shows.* The OSD is not running: check
  the unit as above.
- *The bar never hides.* Something keeps feeding it, or the timeout is
  huge; the timeout is at the top of `~/.config/wob/wob.ini`.
- *`scoot-audio-sink list` is empty.* PipeWire has no sinks (a VM, or
  Bluetooth reconnecting).
- *Two bars stack.* Another OSD (wob, swayosd) runs beside this one:
  turn this one off (`audio.enable = false`) or uninstall the other.
- *The bar shows the wrong screen's brightness.* It shows the average
  across all backlights.
