---
title: Displays
description: "Scale and power that follow the connected set when you dock and undock."
url: /desktop/displays/
sidebar_label: "Displays"
order: 15
---

Scale and power can follow the monitors you have connected: dock, and
the external panel comes up at its own scale (and the lid panel can go
dark); undock, and the laptop panel takes over, lit again:

```nix title="home.nix"
programs.scoot.desktop.displays.profiles = [
  {
    name = "docked";
    outputs = [ "eDP-1" "DP-1" ];
    scale = {
      "DP-1" = 1.0;
      "eDP-1" = 2.0;
    };
  }
  {
    name = "undocked";
    outputs = [ "eDP-1" ];
    scale = { "eDP-1" = 2.0; };
  }
];
```

A profile names the exact set of connected outputs it answers
(connector names, as `scoot msg outputs` lists them) and sets, per
output, a scale and whether it stays off. It does not place outputs
(they pack left to right in connection order), set modes, or match on
make and model. The `scoot-displays` user unit matches at session
start, on every plug, unplug and mode change (2 s after the first of a
burst), and, with the [idle policy](./idle-lock.md), when the screens
wake. The first matching profile wins. kanshi does not work with
scoot, which refuses output changes over that protocol; use these
profiles instead.

A match applies live, without writing your config:

- **Scale.** Each output runs at the profile's scale; an output the
  profile gives no scale goes back to your config's scale.
- **Power off.** Outputs in `disabled` power off.
- **Power on.** An output the watcher turned off comes back on as soon
  as no matching profile disables it, so undocking always lights the
  laptop panel, with or without an `undocked` profile.
- **Other power states are left alone.** Screens that idle or you
  turned off stay off.
- **No match.** Every output goes back to your config's scale, and the
  watcher's own offs come back on.

`scoot msg reload` or a restart returns to your config's scales until
the next apply (next plug, idle wake, or `scoot-displays apply`). A
home-manager switch does not. The watcher remembers which outputs it
turned off in `$XDG_RUNTIME_DIR/scoot-displays.off`, across compositor
restarts within one login.

```sh
scoot-displays status
scoot-displays apply
scoot msg outputs
systemctl --user status scoot-displays
```

Changes apply on rebuild/switch; the watcher restarts and re-applies:

| Option | Type | Default | Meaning |
|---|---|---|---|
| `desktop.displays.enable` | bool | `true` with the profile | run the watcher (with no profiles it sets no scale and turns nothing off) |
| `desktop.displays.profiles` | list of profiles | `[]` | profiles, first match wins in list order |
| `profiles[].name` | string (unique) | — | the profile's name, as `status` prints it |
| `profiles[].outputs` | list of strings (non-empty, unique set) | — | the exact set of connected outputs this profile answers |
| `profiles[].scale` | attrset of number (0.5–4.0) | `{ }` | per-output scale; an output with no entry runs at your config's scale (every key names an output in `outputs`) |
| `profiles[].disabled` | list of strings | `[ ]` | outputs powered off under this profile, back on once it no longer applies (each names an output in `outputs`; at least one output stays on) |

Modes cannot change live, so a profile with `mode` fails evaluation.
Set a mode per output in `programs.scoot.settings.outputs` (`{ name =
"DP-1"; mode = "3840x2160"; }`); a static `scale` there is what an
output runs at when no profile scales it.

## Troubleshooting

- *Nothing applies on plug.* `scoot msg outputs` lists the connected
  names; a profile matches only that exact set. `scoot-displays status`
  prints the match (`none` plus the connected set) without changing
  anything.
- *The scale reverted after a reload.* Run `scoot-displays apply`, or
  wait for the next plug.
- *A scale I set by hand reverted.* With profiles, every apply sets
  every output's scale. Put the scale in a profile or in
  `programs.scoot.settings.outputs`.
- *`apply` exits non-zero.* Its stderr and the unit's journal name the
  failed call. An output unplugged mid-apply is common; the next event
  applies again.
- *An output stays dark.* Either the matched profile disables it
  (`status` names the profile), or something else turned it off (idle,
  `wlopm`, a hand `output-power`), which the watcher leaves alone. Wake
  it with input or `scoot msg output-power <id> on` (ids from `scoot
  msg outputs`). Setting `enable = false` stops the watcher as is, so
  an output it turned off stays off until then or the next login.
- *The laptop panel lit up while idle, docked.* A monitor that drops
  its connection in standby looks like an unplug, so the panel lights.
  It goes dark again when the monitor reconnects.
- *A disabled panel lit up after idle.* Without the idle policy,
  something ran `wlopm --on '*'`; `scoot-displays apply` turns it back
  off.
- *Evaluation refuses a profile that "disables every output it
  matches".* Keep at least one output out of `disabled`.
- *Two profiles could match.* Two profiles for one set fail evaluation.
- *The watcher is not running.* Check `systemctl --user status
  scoot-displays` and `scoot-session.target`.
