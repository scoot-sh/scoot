---
title: Keybindings
description: "Every default keybinding, grouped by what you want to do, plus how to rebind."
url: /scoot/keybindings/
sidebar_label: "Keybindings"
order: 7
---

Every default binding, grouped by intent. `Super` is scoot's own modifier
throughout; directions are vim's <kbd>h</kbd> <kbd>j</kbd> <kbd>k</kbd> <kbd>l</kbd>.
The rightmost column is the action string, in the same grammar `scoot msg action`
takes and `[binds]` uses, so each row doubles as a rebind recipe.

## Cheat sheet

The whole map on one card:

| | <kbd>h</kbd> | <kbd>j</kbd> / <kbd>k</kbd> | <kbd>l</kbd> |
|---|---|---|---|
| **<kbd>Super</kbd>** | focus column left | focus window down / up | focus column right |
| **+ <kbd>Shift</kbd>** | move column left | move window down / up | move column right |
| **+ <kbd>Alt</kbd>** | consume / expel | — | consume / expel |
| **+ <kbd>Ctrl</kbd>** | — | focus workspace down / up | — |
| **+ <kbd>Ctrl</kbd>+<kbd>Shift</kbd>** | — | carry window to workspace down / up | — |

| | |
|---|---|
| <kbd>Super</kbd>+<kbd>1</kbd>…<kbd>9</kbd> / +<kbd>Shift</kbd> | go to workspace N / carry window there |
| <kbd>Super</kbd>+<kbd>comma</kbd> / <kbd>period</kbd> (+<kbd>Shift</kbd>) | focus output left / right, wrapping (carry with <kbd>Shift</kbd>) |
| <kbd>Super</kbd>+<kbd>r</kbd> / <kbd>f</kbd> / <kbd>m</kbd> | cycle width / fullscreen / maximize |
| <kbd>Super</kbd>+<kbd>Space</kbd> / +<kbd>Shift</kbd>+<kbd>Space</kbd> | focus floating vs strip / float or un-float |
| <kbd>Super</kbd>+<kbd>Return</kbd> / <kbd>q</kbd> / <kbd>Shift</kbd>+<kbd>e</kbd> | terminal / close window / quit (asks first) |
| <kbd>Super</kbd>+<kbd>Shift</kbd>+<kbd>/</kbd> | show the live keymap (this page, in a terminal) |
| <kbd>Super</kbd>+<kbd>Escape</kbd> | lock the screen |
| <kbd>Super</kbd>+<kbd>Shift</kbd>+<kbd>t</kbd> | next look (wraps; nothing while locked) |
| <kbd>Super</kbd>+<kbd>Shift</kbd>+<kbd>p</kbd> | pick a look or wallpaper |
| <kbd>Alt</kbd>+<kbd>Tab</kbd> or <kbd>Super</kbd>+<kbd>Tab</kbd> (+<kbd>Shift</kbd>) | window switcher: back to recent windows |
| <kbd>Alt</kbd>+<kbd>&#96;</kbd> or <kbd>Super</kbd>+<kbd>&#96;</kbd> (+<kbd>Shift</kbd>) | the same, among the focused app's windows |

## Move around

| Keys | Does | Action |
|---|---|---|
| <kbd>Super</kbd>+<kbd>h</kbd> / <kbd>l</kbd> | Focus column left / right | `focus-column left\|right` |
| <kbd>Super</kbd>+<kbd>j</kbd> / <kbd>k</kbd> | Focus window down / up | `focus-window down\|up` |
| <kbd>Super</kbd>+<kbd>Ctrl</kbd>+<kbd>j</kbd> / <kbd>k</kbd> | Focus workspace down / up | `focus-workspace down\|up` |
| <kbd>Super</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | Focus workspace 1–9 directly | `focus-workspace-index N` |
| <kbd>Super</kbd>+<kbd>comma</kbd> / <kbd>period</kbd> | Focus output left / right (wraps) | `focus-output-left\|right` |
| <kbd>Super</kbd>+<kbd>Space</kbd> | Move focus between floating windows and the strip | `toggle-floating-focus` |

Targeting a workspace that doesn't exist yet does nothing. Empty
workspaces are dropped, so an index is only valid against the list it was
read from.

## Switch windows

| Keys | Does | Action |
|---|---|---|
| <kbd>Alt</kbd>+<kbd>Tab</kbd>, <kbd>Super</kbd>+<kbd>Tab</kbd> | Open the window switcher on the previous window, or step to the next | `switcher next` |
| <kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>Tab</kbd>, <kbd>Super</kbd>+<kbd>Shift</kbd>+<kbd>Tab</kbd> | Open it on the oldest window, or step back | `switcher prev` |
| <kbd>Alt</kbd>+<kbd>&#96;</kbd>, <kbd>Super</kbd>+<kbd>&#96;</kbd> | Open it with the focused app's windows only, on the previous one, or step to the next | `switcher next-same-app` |
| <kbd>Alt</kbd>+<kbd>Shift</kbd>+<kbd>&#96;</kbd>, <kbd>Super</kbd>+<kbd>Shift</kbd>+<kbd>&#96;</kbd> | Open it with the focused app's windows only, on the oldest one, or step back | `switcher prev-same-app` |

<kbd>&#96;</kbd> is the key above <kbd>Tab</kbd> on a US keyboard; its name in
`[binds]` is `grave`. On US international that key is `dead_grave`.
There, and on a layout without the key, bind the two `same-app` actions
yourself, such as `"super+dead_grave" = "switcher next-same-app"`.

Release the modifier to switch. The keys that work while it is open, and
the `[switcher]` settings, are on [Windows](./windows.md#window-switcher).
Two more actions take no key by default: `focus-recent N` switches straight
to the Nth most recent window (`1` is the previous one), and `switcher
commit` / `switcher cancel` close an open switcher. `repeat` and
`allow_when_locked` are ignored on these binds and on `lock`, and none of
them can be a scroll bind.

## Move windows

| Keys | Does | Action |
|---|---|---|
| <kbd>Super</kbd>+<kbd>Shift</kbd>+<kbd>h</kbd> / <kbd>l</kbd> | Move column left / right | `move-column left\|right` |
| <kbd>Super</kbd>+<kbd>Shift</kbd>+<kbd>j</kbd> / <kbd>k</kbd> | Move window down / up | `move-window down\|up` |
| <kbd>Super</kbd>+<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>j</kbd> / <kbd>k</kbd> | Move window to workspace down / up | `move-window-to-workspace down\|up` |
| <kbd>Super</kbd>+<kbd>Shift</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | Move window to workspace 1–9 | `move-window-to-workspace-index N` |
| <kbd>Super</kbd>+<kbd>Shift</kbd>+<kbd>comma</kbd> / <kbd>period</kbd> | Move window to output left / right (and follow it) | `move-window-to-output-left\|right` |
| <kbd>Super</kbd>+<kbd>Alt</kbd>+<kbd>h</kbd> / <kbd>l</kbd> | Consume into / expel from a column | `consume-or-expel left\|right` |

## Shape windows

| Keys | Does | Action |
|---|---|---|
| <kbd>Super</kbd>+<kbd>r</kbd> | Cycle the column's width | `cycle-column-width` |
| <kbd>Super</kbd>+<kbd>f</kbd> | Fullscreen on / off | `toggle-fullscreen` |
| <kbd>Super</kbd>+<kbd>m</kbd> | Maximize on / off (bar stays visible) | `toggle-maximize` |
| <kbd>Super</kbd>+<kbd>Shift</kbd>+<kbd>Space</kbd> | Float the window, or put it back | `toggle-floating` |
| <kbd>Super</kbd>+drag | Move / resize a floating window (left / right button) | `[floating] modifier` |

## Launch and leave

| Keys | Does | Action |
|---|---|---|
| <kbd>Super</kbd>+<kbd>Return</kbd> | Open a terminal (`foot`) | `spawn foot` |
| <kbd>Super</kbd>+<kbd>q</kbd> | Close the focused window | `close` |
| <kbd>Super</kbd>+<kbd>Shift</kbd>+<kbd>e</kbd> | Quit scoot, [after asking](#quit-asks-first) | `quit` |
| <kbd>Super</kbd>+<kbd>Shift</kbd>+<kbd>/</kbd> | Show the live keymap in a terminal pager | `show-keymap` |
| <kbd>Super</kbd>+<kbd>Escape</kbd> | Lock the screen: the [`[lock] command`](./configure.md#lock), scootlock unless you name another. An agent injecting it over `scoot msg key` locks itself out: nothing over IPC unlocks. | `lock` |

### Quit asks first

Quitting closes every open program, and unsaved work is lost, so
<kbd>Super</kbd>+<kbd>Shift</kbd>+<kbd>e</kbd> only asks. scoot shows
"Quit scoot?" on every screen, with no bar or launcher needed:

- <kbd>Enter</kbd> on its own quits.
- <kbd>Esc</kbd>, any other key, a click or a pen tap keeps the
  session. The window below does not receive it, and your wheel does not scroll it.
- A key that is itself a binding closes the question and does what it is
  bound to. Pressing the quit keys again leaves the question up.
- Keys sent with `scoot msg` do not answer a question that your keys asked. They run
  their bindings or go to the focused window, as they would without it. A
  click sent that way does answer: it keeps the session.

The question goes away if the session locks, the last screen turns off or
you switch to another VT.

`scoot msg action quit` [quits at once](../msg/actions.md). To quit without
the question from a key, bind that command:

```toml title="config.toml"
[binds]
"super+shift+e" = "spawn scoot msg action quit"
```

## Looks

| Keys | Does | Action |
|---|---|---|
| <kbd>Super</kbd>+<kbd>Shift</kbd>+<kbd>t</kbd> | Next look (wraps through the catalog) | `spawn scoot look next` |
| <kbd>Super</kbd>+<kbd>Shift</kbd>+<kbd>p</kbd> | Choose a look and its wallpaper in the [look picker](../scootlaunch/looks.md) | `spawn scoot look pick` |

Both binds do nothing while the session is locked; `scoot look current`
names the active look. See [Looks](../looks/index.md#cycle-and-preview) for
`prev`, `random` and timed previews.

The desktop profile adds three groups on top of these defaults:
<kbd>Super</kbd>+<kbd>d</kbd> opens the app launcher and
<kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Space</kbd> its run mode (PATH
executables beside the apps), see
[the desktop profile](../desktop/launcher.md); the Fn-row
hardware keys (brightness, volume and mute, mic mute, media) plus
`Print` screenshots and the `Super` desktop actions; and an
on-screen display over the volume, brightness and mic-mute keys, see
[the desktop profile](../desktop/keys.md)
and [the OSD](../desktop/sound.md).

Under `--tty`, <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>F1</kbd>…<kbd>F12</kbd>
additionally switch VTs. They always win over config binds, so the recovery
path survives a bad config.

## Show the keymap

<kbd>Super</kbd>+<kbd>Shift</kbd>+<kbd>/</kbd> opens the live keymap in a
terminal: every combo the running session binds, where each came from, and
the config binds that were skipped with their reasons. `scoot msg binds`
prints the same:

```sh
scoot msg binds
scoot msg binds --json
```

It is the live merged result (defaults, your `[binds]`, and `--tty`'s VT
switches), never a re-read of the file. The terminal is
`xdg-terminal-exec` when it is on `PATH`, else the `Super+Return` bind's
terminal when that bind is a `spawn`, else `foot`. It pages through `less`
when installed. The bind does nothing while the session is locked.

## Change one binding

Bindings live in `[binds]` in `~/.config/scoot/config.toml`, as `"combo" =
"action string"` ([the bind grammar](#the-bind-grammar)). To open a
different terminal:

```toml title="config.toml"
[binds]
"super+Return" = "spawn alacritty"
```

Then apply it without restarting:

```sh
scoot msg reload
```

Keybindings reload live; see [Reloading the
config](./configure.md#reloading-the-config) for what needs a restart. A
mistake never stops scoot from starting: it logs the problem and uses the
default. `scoot --print-default-config --write` writes the whole commented
file once (it refuses to overwrite).

## The bind grammar

A `[binds]` entry is `"combo" = "action string"`. A combo is
`modifier+modifier+...+key` (`super+shift+h`), or a bare key with no
modifier (`"Return" = "close"` intercepts every unmodified press of that
key). Whitespace around `+` is ignored. Modifier names are
case-insensitive: `ctrl`/`control`, `shift`, `alt`,
`super`/`logo`/`meta`/`cmd`. The key is an xkb keysym name, matched
exactly then case-insensitively, or one of the four [scroll
directions](#scroll-binds). Binds match a key's *unshifted* symbol, so
`"A"` means plain `a`: write `"shift+a"` for the Shift chord.

A bind that doesn't parse is skipped with a warning, and `scoot msg binds`
lists it with its reason; everything else still loads. Two combo strings
that resolve to the same combination (`"Super+H"` and `"super+h"`) are
*both* skipped.

To remove a default instead of rebinding its combo, unbind it:

```toml title="config.toml"
[binds]
"super+h" = "none"
```

The key then reaches the focused app like any other unbound key. Removing
the line brings the default back. `scoot msg binds` shows the removal as
`config (unbinds default: <old action>)`; an unbind with nothing to remove
warns and is listed as skipped. The table form takes it too (`{ action =
"none" }`).

A bind can also be a table with the action under `action` and two opt-ins:

```toml title="config.toml"
[binds]
"XF86AudioRaiseVolume" = { action = "spawn wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%+", repeat = true, allow_when_locked = true }
```

| Field | Type | Default | Effect |
|---|---|---|---|
| `action` | string | required | The action string. |
| `repeat` | bool | `false` | Re-fire while the key is held, as soon and as often as [`[keyboard]`](./configure.md#keyboard) says: after 200 ms, then 25 times a second by default, and never with `repeat_rate = 0`. `quit` and `close` never repeat; flagging them warns and runs the bind once. |
| `allow_when_locked` | bool | `false` | Let a `spawn` bind fire while the session is locked (volume, brightness and media keys on the lock screen). [Layout switches](#switch-keyboard-layouts) always do, and any other action ignores it. `scoot msg action ...` stays refused while locked, except `action lock`, which answers `ok` and, over a crashed locker's red screen, runs the [`[lock] command`](./configure.md#lock). |

A table missing its `action`, or with a non-boolean flag, warns and falls
back; an unknown field warns and is ignored.

What `Super+f` (fullscreen) and `Super+m` (maximize) do to the layout is on
[Protocols](./protocols.md#fullscreen).

## Switch keyboard layouts

With more than one layout in [`[keyboard] layout`](./configure.md#keyboard),
bind a key to go between them. No key does by default.

```toml title="config.toml"
[keyboard]
layout = "us,de"

[binds]
"super+ctrl+space" = "switch-keyboard-layout next"
"super+ctrl+1" = "switch-keyboard-layout-index 0"
```

`switch-keyboard-layout next` and `prev` go around; `-index N` goes to one
of them, counted from 0. These binds work on the lock screen too, so you can
type a password that needs the other layout. XKB's own toggles work as
well, for example `options = "grp:alt_shift_toggle"`.

## Scroll binds

A bind can name a scroll direction instead of a key: `scroll-left`,
`scroll-right`, `scroll-up` or `scroll-down`, with any modifiers.

```toml title="config.toml"
[binds]
"super+scroll-left"  = "focus-column left"
"super+scroll-right" = "focus-column right"
"super+scroll-up"    = "focus-window up"
"super+scroll-down"  = "focus-window down"
```

This is how a mouse wheel, a tilt wheel or a two-finger touchpad scroll
moves the strip, including in a VM guest (vfkit, UTM, QEMU), which gets
two-finger scrolls but no multi-finger gestures. No scroll binds are set by
default, and the desktop profile adds none. Scroll binds reload live.

- **Direction is what the apps see**, with the device's
  `natural_scroll` applied. If it feels backwards, set that under
  [`[touchpad]`](./configure.md#touchpad) or [`[mouse]`](./configure.md#mouse),
  or swap the binds.
- **Steps.** A wheel fires once per click. A touchpad fires once per
  [`[scroll] step`](./configure.md#scroll) units of motion (`60` by
  default), carrying the remainder over. One event fires at most 8 steps,
  and `close`, `quit` and `show-keymap` at most one. The partial step is
  dropped when the direction reverses, the modifier is let go, a touchpad
  scroll ends, or 300 ms pass without an event.
- **A scroll a bind takes never reaches the window.** With no matching bind
  the scroll reaches the window unchanged, one axis at a time: bind only
  the vertical directions and sideways scrolling still reaches the window.
  A touchpad scroll is taken or left whole, even if you let go of the
  modifier partway.
- **Not while locked**, except a `spawn` bind with `allow_when_locked` and
  the [layout switches](#switch-keyboard-layouts).
- **Virtual pointers** (wayvnc and other remote-control tools) run scroll
  binds only with `[virtual_input] binds = true`.
- **`repeat` is ignored** on a scroll bind, with a warning.
- **A bare scroll bind** (`"scroll-down" = "..."`) takes every downward
  scroll everywhere; legal, rarely what you want.

A bad direction name is skipped with a warning naming the four valid ones.
`scoot msg pointer scroll 0 15` is one wheel click for testing; it holds no
modifier, so over IPC only a bind with no modifier can be driven.

## Touchpad gestures

A three-finger swipe (four with `swipe_fingers` in
[`[gestures]`](./configure.md#gestures)) moves the strip. Two-finger
scrolling is not a gesture and stays the window's. Swipes with another
number of fingers do nothing, unless
[`client_gestures = true`](./configure.md#gestures) hands them, with pinch
and hold, to the window under the pointer.

- **Sideways**, the strip follows your fingers. Lift and the nearest column
  takes the focus, its left edge at the usable edge; a quick flick goes one
  column further. The view eases into place with your
  [`[animation]`](./configure.md#animation) curve, or snaps with animation
  off.
- **Up and down**, one step when the swipe ends, if it travelled far
  enough: the next or previous workspace, or window in the column, as
  `vertical` says.
- **One direction per swipe**, decided by the first bit of travel.
- **`natural`** (default `true`): the content follows the fingers. `false`
  reverses both directions. It is separate from
  [`[touchpad] natural_scroll`](./configure.md#touchpad), which governs
  two-finger scrolling only.
- **Whole swipes only.** A swipe is scoot's or the window's from first touch
  to last. One cut short settles back and changes nothing.
- **Not while locked, not over a fullscreen window** (with
  `client_gestures`, the fullscreen window receives it).
- **While the view moves, clicks and `scoot msg windows` go by where the
  windows will settle**, not where they are drawn.

> **Symptom:** nothing happens on a swipe in a VM or over remote desktop.
> The host keeps multi-finger swipes, so the guest never receives them.
> Use [scroll binds](#scroll-binds) there.

Swipes come from libinput on `--tty`. A `--nested` scoot gets them from its
host when the host offers `zwp_pointer_gestures_v1` (an outer scoot does
with `client_gestures = true`); see [Nested
sessions](./backends.md#gestures-in-a-nested-session).

## Global shortcuts

Some apps want a key that works whichever window has focus: push-to-talk, a
record toggle. The app registers its shortcut over IPC, and *you* assign
the chord, in `[global_shortcuts]` keyed by `app-id:shortcut-id`:

```toml title="config.toml"
[global_shortcuts]
"org.example.recorder:toggle-record" = "super+ctrl+r"
```

The app's preferred trigger is only a hint, never bound for you. Nothing
fires until you bind it, here or with `scoot msg shortcut-bind`:

```sh
scoot msg shortcuts
scoot msg shortcut-bind org.example.recorder toggle-record super+ctrl+r
scoot msg shortcut-bind org.example.recorder toggle-record reset
scoot msg subscribe global-shortcut
```

- **Compositor binds win.** A chord the keymap already holds is listed as
  `conflicted` and never fires; so is the loser of two registrations on
  one chord.
- **Nothing fires while locked**, and key repeat never re-fires a shortcut.
  The release of an intercepted press is always swallowed.
- **Registrations die with the connection** that made them. A reload
  re-resolves the file's chords and tells subscribers to re-list.
- **Bounds:** 64 shortcuts per connection, 512 in all,
  `preferred_trigger` at most 256 bytes and `description` at most 1024.
  Past those, `shortcut-register` is refused.
- **Any same-user connection** can bind, drop or subscribe to any
  registration. That is the same trust boundary as the rest of IPC, which
  can already type and take screenshots.

### Portal backend

Portal clients (OBS, chat apps) speak
`org.freedesktop.portal.GlobalShortcuts`, served by
`scoot-globalshortcuts-portal`. Install it, then bind as above: the app's
`BindShortcuts` call registers its shortcuts and your chord is the trigger.

```nix title="configuration.nix or home.nix"
# standalone; not part of the desktop profile
programs.scoot-globalshortcuts-portal.enable = true;
```

The deb, rpm and Arch packages ship the backend with its user unit, D-Bus
activation file and portal file.

One portal session holds one app's shortcuts, and they go when the session
closes or the app exits. If the compositor restarts, the backend registers
them again and your chords come back from `[global_shortcuts]`. The
portal's `ConfigureShortcuts` does nothing: assignment lives in your config
file, picked up on the next reload.
