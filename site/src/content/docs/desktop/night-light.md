---
title: Night light
description: "Warm the screen after dark with wlsunset or gammastep."
---

Night light is on with the profile: the screen fades to amber across
the evening instead of snapping at sunset.

```nix title="configuration.nix and home.nix"
programs.scoot.desktop = {
  enable = true;
  # Warmer nights, or a fixed schedule of your own:
  # nightlight.nightTemp = 3000;
  # nightlight.sunrise = "06:30";
  # nightlight.sunset = "21:30";
  # No warming at all on this box:
  # nightlight.enable = false;
};
```

`wlsunset` runs as a user unit in the scoot session, on a fixed
schedule by default (07:00 and 19:00, over 15 minutes), with no
location lookup or network. It sleeps between transitions. For sunset
where you are, use `gammastep` with `latitude` and `longitude`.

The night temperature follows the look: hearth, sumi, frostline,
graphite and matte-ink warm to 3400 K, afterglow and nocturne to
3600 K, linen to 4200 K. Your `nightTemp` wins, and
`theme.targets.nightlight.enable = false` uses the plain 3500 K. The
day stays 6500 K, which changes nothing.

Warming stays on while locked and follows new outputs without setup.
In `--headless` or `--nested` sessions it changes nothing on screen.
Screenshots (`scoot msg screenshot`) show the unwarmed frame; see
[Screenshots](../msg/screenshots.md#pre-lut-captures-show-the-unmodified-frame).

Changes apply on rebuild/switch, without logging out:

| Option | Type | Default | Meaning |
|---|---|---|---|
| `desktop.nightlight.enable` | bool | `true` with the profile | warm the screen |
| `desktop.nightlight.daemon` | enum (`"wlsunset"`, `"gammastep"`) | `"wlsunset"` | the program |
| `desktop.nightlight.dayTemp` | int (Kelvin, 1000–10000) | `6500` | day color temperature (neutral) |
| `desktop.nightlight.nightTemp` | int (Kelvin, 1000–10000, below `dayTemp`) | `3500` (or the look's, above) | night color temperature (lower is warmer) |
| `desktop.nightlight.sunrise` / `.sunset` | string (`HH:MM`) | `"07:00"` / `"19:00"` | fixed schedule (read only without `latitude`/`longitude`) |
| `desktop.nightlight.latitude` / `.longitude` | number or null | `null` (fixed schedule) | where you are, in decimal degrees; set both for location mode (`gammastep` needs both) |
| `desktop.nightlight.duration` | int (seconds, 0–7200) | `900` | how long the transition takes (fixed schedule only; `0` snaps) |
| `desktop.nightlight.gamma` | number (0.1–10) | `1.0` | extra gamma multiplier (neutral) |
| `desktop.nightlight.package` | package or null | the daemon's tool (null off Linux) | your own build of the chosen daemon; null with the switch on fails evaluation |
| `desktop.theme.targets.nightlight.enable` | bool | `true` | warm to the look's night temperature; `false` keeps the plain default (or your value) |

```nix title="configuration.nix and home.nix"
programs.scoot.desktop = {
  enable = true;
  # Sunset where the box is, not fixed times:
  nightlight.daemon = "gammastep";
  nightlight.latitude = 37.33;
  nightlight.longitude = -121.89;
};
```

To switch the look itself at sunrise and sunset, run
[`scoot look auto --sun`](../looks/index.md#at-sunrise-and-sunset). It
does not read `desktop.nightlight.latitude`; pass the same numbers as
`--latitude` and `--longitude`.

Force night now (wlsunset only): `systemctl --user kill -s USR1
scoot-nightlight.service` cycles forced day, forced night, then back to
the schedule. There is no key for it.

## Troubleshooting

- *The screen never warms.* Check `systemctl --user status
  scoot-nightlight`, and that a hand-started session reaches
  `scoot-session.target` with `WAYLAND_DISPLAY` imported ([on the
  desktop page](./index.md#which-sessions-start-the-units)). Check the
  clock against the schedule. Running `wlsunset -S 00:00 -s 23:59` by
  hand shows its error; stop it afterwards.
- *Two daemons fight over the outputs.* Only one can hold an output.
  Turn off the others (home-manager's `services.wlsunset`, a
  hand-started one).
- *A screenshot shows no warming.* Expected (above). To check the
  hardware state, read it with `drm_info` or `modetest`.
- *Nothing warms on Apple silicon.* scoot uses the display's color
  matrix there, since it has no gamma table. If warming still fails,
  check `drm_info` for a `CTM` property; without it nothing can warm.
- *`gammastep` exits at once.* It needs `latitude` and `longitude`;
  evaluation refuses one without the other. Or use `wlsunset`.
- *A bad time or temperature fails the rebuild.* Times are 24-hour
  `HH:MM`; temperatures are 1000–10000 with night at or below day;
  the transition is 0–7200 seconds.
