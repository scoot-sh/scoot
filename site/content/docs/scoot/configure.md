---
title: Configure scoot
description: "The config file, live reload, autostart, and what happens when the file is wrong."
url: /scoot/configure/
sidebar_label: "Configure"
order: 2
---

One TOML file holds everything (layout, appearance, animation, input devices,
outputs, binds, global shortcuts, floating rules, autostart, wallpaper), and most of it
re-applies live with `scoot msg reload`. No config file yet?
`--print-default-config` writes a starting one (below).

## The config file

`--config PATH` loads a TOML file explicitly. Without it, scoot looks
for `$XDG_CONFIG_HOME/scoot/config.toml`, falling back to
`~/.config/scoot/config.toml`, and runs on built-in defaults if
neither exists. Twenty-one optional tables: `[layout]`, `[appearance]`,
`[animation]`, `[scroll]`, `[touchpad]`, `[mouse]`, `[keyboard]`, `[gestures]`, `[output]`, `[[outputs]]`, `[renderer]`, `[tty]`, `[xwayland]`, `[virtual_input]`,
`[autostart]`, `[floating]`, `[switcher]` (see [Windows](./windows.md#configure-the-switcher)), `[wallpaper]`, `[binds]`, `[global_shortcuts]`, `[settings]` (the [settings file](#the-settings-file)), plus any number of
`[[window_rule]]` entries. Every field in every table is itself
optional and defaults independently, so a config that only sets `gap`
leaves everything else at its built-in default.

```sh
scoot --print-default-config > ~/.config/scoot/config.toml
```

writes a starting file to stdout: every key, commented out, with its
default as the value. `--write` writes it to the default location instead,
private to you (`0o600`), and refuses to overwrite a file already there.
Without the `scoot` binary, copy the [example below](#example-configtoml).

### Failure semantics

An explicit `--config PATH` that doesn't exist or can't be read is a
hard startup error. Otherwise scoot logs a problem and falls back rather
than refusing to start, except for the last case below:

- No file at the *default* path: silent (a fresh install).
- Malformed TOML, an unknown field, or a wrong-typed field **anywhere
  in the file**: logged as an error, and the *entire* file is discarded
  for full built-in defaults. A single bad field in `[layout]` also
  throws away an otherwise-valid `[binds]` table.
- One bad `[appearance]` color, one bad `[binds]` entry, one bad
  `[autostart]` entry, or one unusable `[[window_rule]]`: logged as a
  warning, and only that field/bind/entry/rule falls back and everything
  else still applies.
- Anything wrong inside `[wallpaper]`: logged as an error, and only the
  wallpaper is skipped and the rest of the file applies.
- A set-but-unusable `[tty] gpu`: a hard startup error naming the key,
  not a silent fallback to the automatic pick. The same for
  `[renderer] backend = "gpu"` with no working EGL.

A broken config never leaves you without a session: scoot starts with
something usable and says what's wrong in the log.

## The settings file

Settings you change while scoot runs, in the
[settings window](./settings-window.md) or with `scoot msg set`, go in a file
of their own, `~/.config/scoot/settings.toml`, and take effect at once:

```sh
scoot msg set touchpad.tap false mouse.speed 0.3
scoot msg set outputs.DP-1.scale 1.5
scoot msg unset touchpad.tap      # back to the default
scoot msg settings                # every setting, its value and what set it
```

scoot never writes `config.toml`. A key that `config.toml` sets wins over the
settings file, and `set` refuses it and names the file. Everything else in
`config.toml` keeps working as before, and you need neither file.

| | |
|---|---|
| Can be set | Every key with one value that applies live, and the scale, mode and position of each output. Not commands, binds, rules, the wallpaper, or what needs a restart. |
| Order | Default, then the look, then the settings file, then `config.toml`. |
| By hand | Edit it like `config.toml`, then `scoot msg reload`. scoot keeps your comments. A value it cannot use is skipped with a warning in the log. A file that is not valid TOML is not used at all: a reload says where the mistake is and keeps your settings as they are. |
| With `--config PATH` | Nothing is saved unless that config names a file. |
| `--headless`, `--private-look` | Changes last until the session ends and are not saved. |

To keep the file with your dotfiles, name it in `config.toml`:

```toml title="config.toml"
[settings]
file = "~/dotfiles/scoot/settings.toml"   # from / or ~/
```

If the new file does not exist, the next start or reload writes what you had
already chosen there. With home-manager, set
[`programs.scoot.settingsFile`](../reference/nix.md#keep-settings-in-your-dotfiles).

**Try a change first.** A wrong display mode can leave you with a black screen.
With `--try`, scoot takes the change back by itself unless you keep it:

```sh
scoot msg set outputs.DP-1.mode 2560x1440 --try 15000   # milliseconds
scoot msg set --keep                                    # or --undo
```

A second `--try` joins the first and starts the time again, so both are kept or
go back together. A reload ends it.

## Reloading the config

Two triggers re-read the startup file and re-apply what can go live:

- `scoot msg reload`, which answers with an applied-vs-refused report;
- `kill -HUP <compositor pid>`, the same with the summary in the
  compositor log.

The file is not watched: a reload happens only on these two triggers.

**Applied live:** layout (gap, column widths, default width), output
scales and positions, `[[outputs]]` modes (a live resize per backend;
`--nested` refuses them because the host owns the size), appearance (ring, background, corners, cursor), animation
(enabled, duration, easing), `[scroll] step`, `[touchpad]`, `[mouse]`, `[keyboard]` (all but `num_lock`), `[gestures]` (all but `client_gestures`), the whole
`[binds]` table (scroll binds included), the `[global_shortcuts]` chords, new `[autostart]` spawn entries, `[floating]` and the
`[[window_rule]]`s (for windows that map after the reload), `[switcher]`
(from the next switcher), `[lock]` (a new `idle_timeout` starts the count
over), `[wallpaper]`
(handed to scootbg again), `[xwayland] fractional`. The reply names
each applied field:

```json
{ "type": "reloaded", "applied": ["layout.gap", "binds"],
  "refused": ["tty.gpu (takes effect on restart: the session already drives its device)"],
  "shadowed": ["appearance.background_color"], "invalid": [] }
```

`shadowed` lists every file key that overrides the active look (see
[Appearance](./appearance.md#the-look-layer)); `invalid` lists file keys
whose bad values fell back to the look's. `scope` is `"look"` for a
look-scoped reload (below), `"settings"` for a [`set`](#the-settings-file), and absent otherwise. The look itself lives at
`$XDG_STATE_HOME/scoot/look/scoot.toml` (or
`$SCOOT_LOOK_STATE/look/scoot.toml`); a reload that cannot read it is
refused whole, keeping everything.

**A look-scoped reload** (`scoot msg reload --look`, run by `scoot look
apply`) swaps only what the look supplies (appearance and wallpaper),
under the file as it was last loaded. It never re-reads the file, so
pending edits, autostart entries and binds wait for a plain reload.
`SIGHUP` always runs the plain reload.

**Refused, pending a restart:** `[tty] gpu`, `[renderer]
backend`, `[xwayland] enabled`, `[virtual_input] enabled`,
`[virtual_input] binds`, `[keyboard] num_lock` and `[gestures] client_gestures` take effect on
restart, and each refusal says so. A reload that cannot load the file
answers an `error`, keeps the running config untouched, and logs; it never
falls back to defaults or half-applies.

Under `--tty` a reload cannot remove the `Ctrl+Alt+F1..F12` VT switches:
they override any colliding file bind, with a warning. A reload applies
while the session is locked, except new autostart entries, which wait for
the first unlocked reload.

A successful reload drops every `scoot msg output-scale` set at runtime,
so the outputs go back to the file's scales ([Outputs](./outputs.md)).
Each dropped scale the file disagrees with is listed in `applied` as
`outputs.<name>.scale`.

> **Symptom:** a reload changed nothing and both lists are empty.
> The file and the session already agree. Edit first, then reload.

## Autostart

| Field | Type | Default | Reload | Meaning |
|---|---|---|---|---|
| `commands` | array of strings | `[]` | new `spawn` entries run once each | Action strings to run once each, in file order, at session startup — before the `--` command. |

Each entry is an action string: anything `scoot msg action` would
accept and a `[binds]` value could contain:

```toml title="config.toml"
[autostart]
commands = [
    "spawn waybar",
    "spawn mako",
]
```

A malformed entry is skipped with a warning; every other entry still runs.
Nothing is supervised: an entry that exits is not restarted. A reload runs
`spawn` entries the session has not seen yet, once each; any other new
entry (`quit` included) is refused by name.

## Lock

| Field | Type | Default | Reload | Meaning |
|---|---|---|---|---|
| `command` | string or array of strings | `"scootlock"` | live | The locker scoot runs, with no shell. A string is split on whitespace, like `spawn`; an array is the arguments as written, like `[switcher] command`, for an argument with a space in it. |
| `idle_timeout` | integer (seconds) | `0` (off) | live; the count starts over | Lock after this long without input. |

```toml title="config.toml"
[lock]
command = "scootlock"
idle_timeout = 600   # lock after ten minutes without input
# or, as arguments: command = ["swaylock", "-f", "-i", "/home/you/My Pictures/lock.png"]
```

Three things run the command:

- `Super+Escape` (the `lock` [action](../msg/actions.md)) and `scoot msg
  lock`. `scoot msg lock --wait` returns once the session is locked.
- `idle_timeout` seconds with no keyboard, pointer or injected input. An app
  holding an idle inhibitor, such as a video player, holds it off; the count
  starts over when the app lets go.
- With `idle_timeout` on, the last screen switching off (an idle daemon's
  `wlopm --off`, or `scoot msg output-power all off`). That screen stays on
  until the lock is in place, then switches off, so it wakes locked. If the
  locker cannot start, exits without locking, or has not locked within 10
  seconds, the screen switches off anyway, unlocked, and the log says why.
  While it waits, `scoot msg outputs` still reports it on. Switching off
  one screen of several locks nothing.

Nothing runs while the session is already locked, or while the locker scoot
started in the last 10 seconds has not locked yet. If the locker crashes
and the screen turns red, `Super+Escape` or `scoot msg lock` starts it
again to take the lock over.

`command` must be the locker itself, staying up until it has locked: a
launcher that exits at once, such as `loginctl lock-session` or a command
that backgrounds the locker, leaves scoot nothing to wait for, so the last
screen switches off without waiting for the lock. An empty `command` (`""` or `[]`) means `scootlock`. `idle_timeout` takes whole seconds up
to 86400 (a day); a larger value is clamped, and a negative or fractional
one leaves idle locking off. Both warn in the log. scootlock checks your
password through PAM: [set up its service first](../scootlock/index.md#set-up-pam-first).

> **Symptom:** `Super+Escape` does nothing.
> Run `scoot msg lock`. An error there names the command that did not
> start: install scootlock or set `command` to your locker. With the
> [desktop profile](../desktop/idle-lock.md), `Super+Escape` runs the
> profile's lock command instead, unless its locker is off.

### Screens off

scoot never switches screens off by itself. Run swayidle for that. `spawn`
splits on whitespace with no shell, so put the swayidle line in a small
script the session starts:

```sh
#!/bin/sh
# ~/.config/scoot/idle.sh
exec swayidle timeout 900 'wlopm --off \*' resume 'wlopm --on \*'
```

The `\*` is required: swayidle runs each command through `sh -c`, which
would expand a bare `*` to file names; `wlopm` needs a literal `*` for
"every output".

```toml title="config.toml"
[autostart]
commands = [
    "spawn /home/you/.config/scoot/idle.sh",
]
```

Panels off after fifteen minutes, back on at the first input. With
`idle_timeout = 600` the session locks at ten. `scoot msg output-power 1
off` switches a panel off over IPC.

## Animation

[`reduce-motion`](#reduced-motion) turns all of this off, whatever is set
here.

| Field | Type | Default | Reload | Meaning |
|---|---|---|---|---|
| `enabled` | boolean | `false` | live, snaps any live slide or fade | Slide tiled windows horizontally and vertically to their new place instead of jumping, and fade new windows in on open (closes snap). |
| `duration_ms` | integer | `150` | live, later slides and fades only | How long one slide or fade takes. `0` snaps immediately. Clamped `0..=500`. |
| `easing` | string | `"ease-out"` | live, later slides and fades only | The curve: `"ease-out"` (default), `"linear"`, or `"spring"` (overshoots ~9% past the target, then settles; still lands exactly on time). Anything else warns and uses the default. |

```toml title="config.toml"
[animation]
enabled = true
duration_ms = 150
easing = "ease-out"
```

Off by default, and free when off. While a slide runs, `scoot msg
windows` and pointer input already use the final geometry, so input hits
the target even during a spring's overshoot. Only newly opened windows fade
in; closes snap, and so do floating, fullscreen and maximized windows.
Switching workspaces slides the whole incoming strip in from the output
edge (right for a higher workspace, left for a lower one); an empty
workspace snaps. Each output animates independently.

## Accessibility

`[accessibility]` holds session-wide preferences that scoot and its apps
follow. They win over the look.

| Field | Type | Default | Reload | Meaning |
|---|---|---|---|---|
| `reduce-transparency` | boolean | `false` | live | Make scootnotify's frosted or translucent surfaces opaque: the notification cards, their pill and the notification center draw their fill at full opacity, with no wallpaper behind it. Windows, the bar, the launcher and the wallpaper are unchanged. |
| `reduce-motion` | boolean | `false` | live | Show everything at its end state at once, with no frames drawn in between. The table under [Reduced motion](#reduced-motion) lists what stops. |

```toml title="config.toml"
[accessibility]
reduce-transparency = true
reduce-motion = true
```

The apps read both over IPC (the [`accessibility` event](../msg/events.md#accessibility)),
so a `scoot msg reload` after editing the file is enough; nothing
restarts. Under another compositor both read as off.

> **Symptom:** you turned `reduce-transparency` on and the cards are still
> frosted. Check that `scoot msg reload` listed
> `accessibility.reduce-transparency` among the applied keys, and that
> `scoot msg subscribe accessibility` prints
> `"reduce_transparency":true`. A scootnotify started before scoot (or
> against another compositor) has no link to it: restart scootnotify.

### Reduced motion

With `reduce-motion = true`:

| What | Instead |
|---|---|
| Window and workspace slides, fade-ins (`[animation]`) | Windows are in place at once. |
| A new look's fading colors, in scoot and in the bar | The new colors show at once. |
| Every wallpaper [transition](../scootbg/transitions.md): the look's, yours in `[wallpaper]`, a workspace's, and `scootbg set --transition` | The new picture shows at once. |
| The bar's popups | They open in place. |
| The launcher | It opens, closes and moves its highlight at once. |
| Notification cards, the notification center and toasts | They appear, move up and go at once. |
| The lock screen's password field | No lift, spinner or shake; its fades take at most 120 ms. |

You need not change the look: its `[effects] motion` and
`[wallpaper] transition` stay as they are, and count again once the setting
is off. The wallpaper you chose stays. scoot, the bar, scootnotify and scootbg
follow a reload at once, the launcher and the lock screen the next time they
open.

The login screen still moves, because it runs before your session: set `motion = "none"` in
[its `greet.toml`](../scootgreet/screen.md#settings).

## Toasts

`[toast]` controls scoot's own brief confirmations: the one-line "Screenshot
saved" a capture script asks for, the warning a reload with a broken key
shows, the "Look changed" after a swap. They are **not** notifications:
they never enter the notification center or its history, never take focus,
and take no input. scootnotify draws one on a corner for `duration` and
drops it.

With a bar running (the default desktop) the volume, brightness and
mic-mute scripts ask the bar first, so its module toast is what shows --
`enable = false` turns off the toasts this table gates, not the bar's
module toast. With no bar and no toast surface (no scootnotify running)
those scripts fall back to the wob OSD. With no bar but a toast surface,
the corner toast shows unless that source is off in `[toast]`, and then
wob shows the level.

| Field | Type | Default | Reload | Meaning |
|---|---|---|---|---|
| `enable` | boolean | `true` | live | The master switch for the toasts this table gates: `false` turns them all off, leaving the bar's module toast alone. |
| `duration` | integer | `2200` | live | How long a toast holds, in milliseconds. Clamped `500..=10000`; a negative value warns and uses the default. |
| `position` | string | `"top-right"` | live | The corner: `"top-right"`, `"top-left"`, `"bottom-right"` or `"bottom-left"`. Anything else warns and uses the default. |
| `screenshot` | boolean | `true` | live | A capture written to a file: the scripts' "Screenshot saved". |
| `clipboard` | boolean | `true` | live | A capture copied to the clipboard: "Screenshot copied". |
| `reload` | boolean | `true` | live | A reload that failed, or found a key to refuse or an invalid value. A clean reload says nothing. |
| `look` | boolean | `true` | live | A look identity change. |
| `volume` / `brightness` / `microphone` | boolean | `true` | live | The no-bar corner toast. With it off the wob OSD still shows the level; the bar's module toast, when one runs, is not this table's either. |

```toml title="config.toml"
[toast]
# enable = true
# duration = 2200
# position = "top-right"
# screenshot = true
# clipboard = true
# reload = true
# look = true
# volume = true
# brightness = true
# microphone = true
```

A position changed while a toast is up applies when the surface next
opens: the toast already on screen keeps its corner. `scoot msg toast SOURCE [MESSAGE] [--value N]
[--max N] [--muted]` asks
for one from a script; the reply is the composed `toast` object when a
subscriber took it, `ok` when the `[toast]` table turns that source off, or
a `warning` when no subscriber is running (a script with an OSD fallback
reads that as "show the OSD"). Workspace switches have no toast: they are
too frequent, and the bar already shows the workspace.

> **Symptom:** a toast never shows although `scoot msg toast` answers
> `toast`. scootnotify subscribes only when it started with a compositor:
> a daemon that came up headless never retries, so restart it once the
> compositor is up. With a compositor, a missing scoot socket is retried
> once a second. Check that both run in the same session (`SCOOT_SOCKET`,
> `WAYLAND_DISPLAY`) and that the `[toast]` source is not off.

## Scroll

`[scroll]` tunes [scroll binds](./keybindings.md#scroll-binds), the
`"super+scroll-down" = "..."` entries of `[binds]`. It has one field.

| Field | Type | Default | Reload | Meaning |
|---|---|---|---|---|
| `step` | number | `60` | live | Units of continuous scroll (two-finger touchpad scroll) per bind step. A wheel click is 15 units, so the default is four clicks' worth. Clamped `1..=10000`; a non-number or non-finite value warns and uses the default. Wheels that report clicks ignore it: one click is one step. |

```toml title="config.toml"
[scroll]
step = 40
```

A smaller step fires more often per swipe.

## Touchpad

`[touchpad]` sets how every touchpad behaves. Out of the box a tap is a
click and the content follows your fingers.

| Field | Type | Default | Reload | Meaning |
|---|---|---|---|---|
| `tap` | bool | `true` | live | A tap is a click: one finger left, two right, three middle. Pressing the pad down works either way. |
| `natural_scroll` | bool | `true` | live | Two-finger scrolling moves the content with your fingers. `false` moves the view instead, as a wheel does. Swipes have [their own `natural`](#gestures). |
| `speed` | number | `0.0` | live | Pointer speed, from `-1` (slowest) to `1` (fastest). Clamped; a non-number or non-finite value warns and uses `0.0`. |
| `acceleration` | string | `"default"` | live | `"adaptive"` moves the pointer further when the finger is fast, `"flat"` always the same distance. `"default"` is what libinput picks for the device. |
| `click_method` | string | `"default"` | live | For a pad that is one big button. `"button-areas"`: the bottom right corner is the right button. `"clickfinger"`: press with two fingers for the right button, three for the middle one. |
| `disable_while_typing` | bool | `true` | live | The pad ignores your palm while you type. Turn it off for games played with keys and pad together. |
| `left_handed` | bool | `false` | live | Swaps the left and right buttons. |

```toml title="config.toml"
[touchpad]
natural_scroll = false
speed = 0.3
click_method = "clickfinger"
```

A device that lacks a feature ignores its key. Changes reach devices
plugged in later too.

## Mouse

`[mouse]` is for everything else that points: mice, trackballs and the
pointing stick of a laptop.

| Field | Type | Default | Reload | Meaning |
|---|---|---|---|---|
| `natural_scroll` | bool | `false` | live | Turning the wheel moves the content instead of the view. |
| `speed` | number | `0.0` | live | As for the touchpad. |
| `acceleration` | string | `"default"` | live | As for the touchpad. `"flat"` is what many games want. |
| `left_handed` | bool | `false` | live | Swaps the left and right buttons. |

```toml title="config.toml"
[mouse]
acceleration = "flat"
```

> **Symptom:** `[touchpad]` or `[mouse]` changes nothing.
> They set real devices, so they work in a `--tty` session only. In a
> `--nested` one the host's settings count. In a VM the touchpad usually
> arrives as a mouse, and the host decides about taps and direction.

## Keyboard

`[keyboard]` picks the layouts and how fast a held key repeats.

| Field | Type | Default | Reload | Meaning |
|---|---|---|---|---|
| `layout` | string | `$XKB_DEFAULT_LAYOUT`, else `"us"` | live | An XKB layout name, or up to four with commas between: `"us,de"`. |
| `variant` | string | `$XKB_DEFAULT_VARIANT`, else none | live | One variant for each layout, in the same order: `",nodeadkeys"` is plain `us` and `de` without dead keys. A `layout` in the file ignores the variable. |
| `options` | string | `$XKB_DEFAULT_OPTIONS`, else none | live | XKB options with commas between, such as `"caps:escape,compose:ralt"`. `""` is none, whatever the variable says. |
| `model` | string | `$XKB_DEFAULT_MODEL`, else `"pc105"` | live | The XKB keyboard model. Few keyboards need it. |
| `repeat_rate` | integer | `25` | live | How many times a second a held key repeats. Clamped `0..=200`; `0` turns repeat off. |
| `repeat_delay` | integer | `200` | live | Milliseconds until a held key starts to repeat. Clamped `50..=5000`. |
| `num_lock` | bool | `false` | restart | Turn Num Lock on when the session starts. |

```toml title="config.toml"
[keyboard]
layout = "us,de"
variant = ",nodeadkeys"
options = "caps:escape"
repeat_rate = 40

[binds]
"super+ctrl+space" = "switch-keyboard-layout next"
```

`man xkeyboard-config` lists every layout, variant and option. How to
switch between layouts is in
[Keybindings](./keybindings.md#switch-keyboard-layouts).

Layouts that XKB does not know are refused whole: a reload says so and
keeps the keyboard you have, and a start logs a warning and uses the
variables, so you can always type. An option that XKB does not know is left
out with a line in the log, and an unknown model is left out without one. New layouts arrive once no key
or button is held down, and the layout you were using stays selected if it is
still there. Caps Lock and Num Lock stay on too, unless the new keyboard has
no key for them.

## Gestures

`[gestures]` sets what a multi-finger touchpad swipe does. A swipe with
exactly `swipe_fingers` fingers is scoot's. What swipes do, and what to
try when nothing happens, is in [Touchpad
gestures](./keybindings.md#touchpad-gestures).

| Field | Type | Default | Reload | Meaning |
|---|---|---|---|---|
| `swipe_fingers` | `3` or `4` | `3` | live | How many fingers make a swipe scoot's. Anything else warns and uses `3`. |
| `horizontal` | string | `"focus-column"` | live | `"focus-column"` scrolls the strip under the fingers and settles on the column it lands on, aligned to the usable edge (`scroll-view-to-column`). `"none"` turns the horizontal swipe off. |
| `vertical` | string | `"focus-workspace"` | live | `"focus-workspace"` or `"focus-window"` fires one step when a vertical swipe ends. `"none"` turns it off. |
| `natural` | bool | `true` | live | The content follows the fingers, as on macOS. `false` reverses both axes. |
| `sensitivity` | number | `1.0` | live | Scales how far the strip follows the fingers; `1.0` is one logical pixel per libinput swipe unit. Raise it if swipes feel short. Clamped `0.1..=10`; a non-number or non-finite value warns and uses `1.0`. |
| `client_gestures` | bool | `false` | restart | Offer windows the `zwp_pointer_gestures_v1` protocol, so a browser or viewer can use the pad's pinch and hold and the swipes that are not scoot's. Anything but `true` or `false` warns and uses `false`. |

```toml title="config.toml"
[gestures]
swipe_fingers = 4
vertical = "focus-window"
natural = false
```

Each bad value falls back to its own default and leaves the rest of the
table alone. With `horizontal` and `vertical` both `"none"`, swipes are not
scoot's at all. A reload applies from the next swipe: one already under
way finishes with the values it began with.

`client_gestures` needs a restart; a reload that changes it is refused and
the other keys still apply. It is off by default because a window that sees
the protocol changes how it treats the touchpad (GTK 4, Firefox and
Chromium use it for pinch zoom and swipe navigation). Turn it on, restart,
and try the apps you use. With it on, pinch, hold and swipes with a finger
count other than `swipe_fingers` go to the window under the pointer.

In a `--nested` session `client_gestures` also decides what scoot asks its
host for: pinch and hold only with it on, swipe always (see
[Gestures in a nested session](./backends.md#gestures-in-a-nested-session)).

```toml title="config.toml"
[gestures]
client_gestures = true
```

> **Symptom:** pinch-to-zoom does nothing in a browser or image viewer.
> `client_gestures` is off, so the window cannot ask for the pad's gestures.
> Set it to `true` and restart scoot; `scoot msg reload` will refuse the change.

## Example config.toml

```toml title="config.toml"
[layout]
gap = 8
column_widths = [0.25, 0.5, 0.75, 1.0]
default_column_width = 1

[appearance]
focus_ring_width = 4
focus_ring_inactive_width = 2
focus_ring_active_color = "#ffaa00"
focus_ring_inactive_color = "#333333"
background_color = "#101014"
cursor_size = 24
cursor_color = "#ffcc66"
# Unset follows $XCURSOR_THEME, then "default" -- i.e. the rest of the
# desktop. Name one here only to override that.
# cursor_theme = "Adwaita"
prefer_no_csd = true

[output]
# 1.0 is correct for a non-HiDPI display; raise it (e.g. 2.0) on a HiDPI
# panel, or text and widgets render far too small.
scale = 1.0

# A HiDPI laptop panel beside an ordinary monitor: each its own scale, by
# the connector name `scoot msg outputs` lists.
# [[outputs]]
# name = "eDP-1"
# scale = 2.0
#
# [[outputs]]
# name = "DP-1"
# mode = "1920x1080"

# [animation]
# Slide tiled windows horizontally and vertically instead of jumping. Off by default.
# enabled = false
# duration_ms = 150
# easing = "ease-out"  # "linear" or "spring"

# [scroll]
# Continuous scroll units per scroll-bind step (a wheel click is 15). Live on reload.
# step = 60

# [touchpad]
# A --tty session's touchpads. Live on reload.
# tap = true                    # a tap is a click
# natural_scroll = true         # the content follows the fingers
# speed = 0.0                   # -1 to 1

# [mouse]
# acceleration = "default"      # "adaptive" or "flat"

# [keyboard]
# XKB names. Unset follows $XKB_DEFAULT_LAYOUT and its kin. Live on reload.
# layout = "us,de"
# options = "caps:escape"
# repeat_rate = 25              # times a second
# repeat_delay = 200            # milliseconds

# [lock]
# The locker Super+Escape and `scoot msg lock` run. Live on reload.
# command = "scootlock"
# idle_timeout = 600            # seconds without input; 0 (the default) is off

# [gestures]
# Multi-finger touchpad swipes. Live on reload.
# swipe_fingers = 3             # 3 or 4
# horizontal = "focus-column"   # or "none"
# vertical = "focus-workspace"  # "focus-window" or "none"
# natural = true                # content follows the fingers
# sensitivity = 1.0             # how far the strip follows the fingers, 0.1..=10
# client_gestures = false       # offer windows pinch/hold/swipe (zwp_pointer_gestures_v1); restart

# [renderer]
# Type string, default "auto". One of "auto" (the default: the GPU
# renderer on real hardware, the CPU renderer everywhere else; never fails
# startup), "cpu" (pixman; needs no graphics device), or "gpu" (GLES;
# scanout on --tty). Restart-only: a reload refuses a changed value.
# --renderer wins over this when both name one, and SCOOT_RENDERER beats
# this when --renderer is absent.
# backend = "auto"

# [tty]
# Uncomment only on hardware where the automatic DRM device search picks
# wrong. Unset means the automatic search picks; --gpu PATH on the command
# line wins over this when both name one. Name the display controller,
# never the render node, and prefer a stable /dev/dri/by-path/... alias.
# gpu = "/dev/dri/by-path/platform-soc:display-subsystem-card"

[binds]
"super+n" = "focus-column right"
"super+shift+n" = "move-column right"
"super+t" = "spawn foot"
"super+y" = "spawn foot -e htop"
"ctrl+alt+space" = "spawn fuzzel"

[autostart]
commands = [
    "spawn waybar",
    "spawn mako",
]

[floating]
# Dialogs, transient and fixed-size windows float when they map; false
# tiles everything except what a rule floats.
auto = true
# Alt+drag moves and resizes floating windows (Super is the default).
modifier = "alt"

# pavucontrol's app id is org.pulseaudio.pavucontrol (`scoot msg windows`
# shows any window's).
[[window_rule]]
match_app_id = "*pavucontrol"
float = true
size = [700, 500]

# Needs scootbg installed (the Nix modules do it for you).
[wallpaper]
image = "~/Pictures/hills.jpg"
mode = "fill"

[wallpaper.output."DP-2"]
color = "#101014"
```

Next: [Layout](./layout.md) and [Appearance](./appearance.md) cover every field of both tables.
