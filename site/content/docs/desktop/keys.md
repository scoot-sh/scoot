---
title: Hardware keys and desktop actions
description: "The profile keymap for hardware keys and desktop actions."
url: /desktop/keys/
sidebar_label: "Hardware keys"
order: 13
---

The profile adds one keymap for hardware keys and desktop actions. The
compositor's own defaults stay window management only.

| Press | Does | Needs (beside the profile) |
|---|---|---|
| `XF86MonBrightnessUp` / `Down` | panel `+5%` / `-5%` | brightnessctl (installed) |
| `XF86AudioRaiseVolume` / `LowerVolume` | default sink `+5%` / `-5%` | PipeWire running |
| `XF86AudioMute` | default sink mute toggle | PipeWire running |
| `XF86AudioMicMute` | default source mute toggle | PipeWire running |
| `XF86AudioPlay` / `Pause` / `Stop` / `Next` / `Prev` | play-pause / pause / stop / next / previous | a player speaking MPRIS |
| `Super+Escape` | lock | `idle.lock.enable`; with it off, [a locker you set up](./idle-lock.md#lock-with-idle-off) |
| `Super+d` | launcher (XDG apps) | `launcher.enable` |
| `Ctrl+Alt+Space` | run menu (`PATH` executables) | `launcher.enable` |
| `Super+v` | clipboard picker | `clipboard.enable` |
| `Super+n` | dismiss visible notifications | `notifications.enable` |
| `Super+Shift+n` | do-not-disturb toggle | `notifications.enable` |
| `Super+Ctrl+n` | show hidden notifications | `notifications.enable` |
| `Super+p` | cycle the power profile | `power.enable` (opt-in) |
| `Print` | screenshot every output into `~/Pictures` | `capture.enable` |
| `Shift+Print` | screenshot a picked region into `~/Pictures` | `capture.enable` |
| `Ctrl+Print` | screenshot a picked region into the clipboard | `capture.enable` |
| `Super+w` | WiFi picker | `apps.network.enable` (NetworkManager running) |
| `Super+b` | Bluetooth picker | `apps.bluetooth.enable` (BlueZ running) |

On an Apple keyboard these are the Fn row: `F1`/`F2` brightness,
`F7`/`F8`/`F9` previous/play/next, `F10` mute, `F11`/`F12` volume
down/up. Volume, brightness and mic-mute show the [on-screen
display](./sound.md). None of these overlaps a compositor default;
`Super+Space` stays float focus.

Changes apply on rebuild/switch plus `scoot msg reload` or a re-login:

| Option | Type | Default | Meaning |
|---|---|---|---|
| `desktop.keys.enable` | bool | `true` with the profile | render the keymap into `[binds]` |
| `desktop.keys.binds.<name>.enable` | bool | `true` | bind that key (`brightnessUp`, `brightnessDown`, `volumeUp`, `volumeDown`, `volumeMute`, `micMute`, `mediaPlay`, `mediaPause`, `mediaStop`, `mediaNext`, `mediaPrev`, `lock`, `launcher`, `launcherRun`, `clipboard`, `notifDismiss`, `notifDnd`, `notifHistory`, `powerProfile`, `captureOutput`, `captureRegion`, `captureClipboard`, `network`, `bluetooth`); `false` leaves it unbound |

A bind you set in `settings.binds` wins over the profile's. Replace
one like this:

```nix title="home.nix"
programs.scoot.desktop.keys.binds.volumeUp.enable = false;
programs.scoot.settings.binds."XF86AudioRaiseVolume" = "spawn wpctl set-volume @DEFAULT_AUDIO_SINK@ 3%+";
```

A plain string carries no flags, so it loses key repeat and working
while locked. Use the table form to keep them (see [the bind
grammar](../scoot/keybindings.md#the-bind-grammar)):

```nix title="home.nix"
programs.scoot.settings.binds."XF86AudioRaiseVolume" = {
  action = "spawn wpctl set-volume @DEFAULT_AUDIO_SINK@ 3%+";
  repeat = true;
  allow_when_locked = true;
};
```

A bind whose tool is missing logs a warning and does nothing; the
session carries on.

## Troubleshooting

- *A Fn key does nothing.* Check the tool first: `brightnessctl get`,
  `wpctl get-volume @DEFAULT_AUDIO_SINK@`, `playerctl status`. Then the
  bind in `[binds]` of `~/.config/scoot/config.toml` after a reload.
  Then `scoot msg key XF86AudioRaiseVolume`: if that works, scoot never
  received the keystroke.
- *Volume or brightness keys die at the lock screen.* The bind lost
  `allow_when_locked`, usually through a plain-string override. A
  working volume bind is a table with `allow_when_locked = true`.
- *Holding volume up steps once.* It should repeat at 25 Hz after
  200 ms; the bind lost `repeat` the same way.
- *`Super+d` (or another desktop bind) opens nothing.* Each bind needs
  its piece's switch, as in the table above, beside the keymap.
