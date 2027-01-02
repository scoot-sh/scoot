---
title: Requests and replies
description: "Every IPC request, type vs key, and what outputs, windows, keyboard and reload replies carry."
url: /msg/requests/
sidebar_label: "Requests"
order: 2
---

Every request, `type` vs `key`, and what the replies carry. All of these
work as `scoot msg <request>`.

## Requests

| Request | What it does |
| --- | --- |
| `version` | The running compositor's version and IPC protocol. `scoot --version` answers without a session (`scoot <version> (ipc protocol <N>)`). The version is the release (`0.2.1`) or the last release plus commits since (`0.2.1+14.g615608c`); compare the protocol number, not the version. |
| `outputs` | Every output's name, rectangle, usable rectangle, scale, power state and the layout gap. |
| `windows` | Every window: id, app id, title, icon, output, workspace, adoption, focus, popup grab. |
| `keyboard` | The active keyboard layout's name and index: which layout the next `type` will produce. |
| `locked` | Whether the session is locked: whether injected input would reach the lock screen instead of the desktop. Answered locked or not. |
| `lock [--wait]` | Lock the session: the `lock` [action](./actions.md), which runs the `[lock] command` ([Lock](../scoot/configure.md#lock)). Answers `ok`, also when the session is already locked; a command that does not start answers `error`. With `--wait` it answers only once the session is locked, `{"type":"locked","locked":true}`, or fails after 10 seconds (a locker that exits without locking). Locked means the compositor has accepted the lock: input reaches only the lock screen from then on, and the screen shows it from the next frame drawn, which can come a refresh after the answer. Wire: `{"type":"action","action":"lock"}`; the wait is the client's (a `lock` subscription, then `locked`). |
| `switcher` | The window switcher's state: whether one is open, its windows most recent first, the selection, and whether its UI is visible (the object the `switcher` [event](./events.md) carries). Answered locked or not. Drive the switcher with the `switcher` [action](./actions.md). |
| `binds [--json]` | The live keymap: every combo, its action, where it came from, its flags, plus config binds that were skipped and why (see [Show the keymap](../scoot/keybindings.md#show-the-keymap)). Without `--json`, an aligned table grouped like the [keybindings page](../scoot/keybindings.md). Answered locked or not. |
| `output-power ID\|all on\|off` | Switch an output's panel off or on, or every output's with `all` (see [Screen power](../scoot/protocols.md#screen-power)). An unknown id is refused. Applies while locked. With [`[lock] idle_timeout`](../scoot/configure.md#lock) on, switching off the last lit output locks the session first, and nothing over IPC unlocks it. Wire: `{"type":"output_power","output":1,"powered":false}`, `output` omitted for `all`. |
| `output-scale ID\|NAME SCALE\|reset` | Set an output's scale live, by id or connector name (`DP-1`), or `reset` it to the config file's. The scale is 0.5 to 4; anything else, and an unknown output, is refused rather than clamped. It beats the file's scale for that connector (a replugged monitor comes back at it) until a successful `reload` or a restart. Applies while locked; refused under `--nested`. What the [display profiles](../desktop/displays.md) watcher drives. Wire: `{"type":"output_scale","output":"DP-1","scale":1.5}`, `output` a number or a name, `scale` `null` for reset. |
| `action ACTION [ARGUMENT...]` | Run a layout action; see [Actions](./actions.md). |
| `reload [--look] [--wait-wallpaper]` | Re-read the config file the session started from and re-apply what can be re-applied live (see [Reloading the config](../scoot/configure.md#reloading-the-config)). `--look` re-reads only the look layer; `--wait-wallpaper` answers only once the wallpaper has changed. The two together are refused. See [`reloaded`](#what-the-replies-carry) below. |
| `look-apply NAME` | Swap the active look and wait for the swap to land: `scoot look apply` for a client with no local files (a Mac driving a VM). Answers `look_applied`, or `error` with nothing touched when the swap is refused (an unknown look, a path as the name, a second swap while one runs). Applies while locked. |
| `looks` | The look catalog in search order, the active look's name, and the session's state directory: what `scoot look list` and `scoot look current` read, for a client with no local files. |
| `shortcut-register APP_ID SHORTCUT_ID [--trigger COMBO] [--description TEXT]` | Register a portal global shortcut (see [Global shortcuts](../scoot/keybindings.md#global-shortcuts)). The trigger is a hint only, never bound automatically: the user assigns the chord in `[global_shortcuts]` or with `shortcut-bind`. Registering the same `(app_id, shortcut_id)` again updates it. At most 64 per connection and 512 in all, trigger at most 256 bytes, description at most 1024 bytes; past any of those it is refused and nothing is stored. Answers `shortcuts`. |
| `shortcut-unregister APP_ID SHORTCUT_ID` | Remove one registration (an unknown one is refused). Answers `shortcuts`. |
| `shortcuts` | Every registered shortcut: app and shortcut id, description, preferred trigger, the user-assigned chord if bound, and whether it is `conflicted` (a compositor bind holds the chord, or another registration won it). |
| `shortcut-bind APP_ID SHORTCUT_ID COMBO\|reset` | Bind a registered shortcut to a chord (`reset`, `null` on the wire, clears it). A chord a compositor bind holds, or a losing collision with another registration, leaves the shortcut listed as conflicted, never firing. Unknown ids and bad chords are refused. Answers `shortcuts`. |
| `settings [--json]` | What `set` can change: each setting, its value and what set it, and the file they are saved in. Without `--json`, an aligned table. Answers [`settings`](#what-the-replies-carry). |
| `set KEY VALUE [KEY VALUE...] [--try MS]` | Change settings now, all of them or none, and save them in the [settings file](../scoot/configure.md#the-settings-file). `KEY` is the table and key of `config.toml` (`touchpad.tap`), or `outputs.NAME.scale`, `.mode` or `.position`. `VALUE` is as in the file with no quotes around text; a position is `X,Y`. A wrong value, a key `config.toml` sets, and a file that cannot be written are refused and change nothing. With `--try` (1000 to 600000) nothing is saved, and scoot takes the change back after that time, even if the client is gone. Applies while locked. Answers `reloaded` with `scope` `"settings"`. Wire: `{"type":"set","changes":[{"key":"touchpad.tap","value":"false"}]}`, and `"for_ms":15000` to try. |
| `set --keep`, `set --undo` | Save what is being tried, or take it back now. Refused when nothing is. Wire: `{"type":"settings_keep","keep":true}`. |
| `unset KEY...` | Take settings out of the settings file, so the look or the default counts again. Wire: `set` with `"value":null`. |
| `screenshot [--output ID] [--out FILE] [--no-cursor]` | Capture an output as PNG, to stdout without `--out`; see [Screenshots](./screenshots.md) and [The pointer in a screenshot](./screenshots.md#the-pointer-in-a-screenshot). |
| `toast SOURCE [MESSAGE...] [--value N] [--max N] [--muted]` | Ask for a brief, history-free confirmation on a corner (see [`[toast]`](../scoot/configure.md#toasts)). `SOURCE` names the event (`screenshot`, `clipboard`, `volume`, `brightness`, `microphone`, or a custom name); without a `MESSAGE` the known sources get their own line, and `--value`/`--max` add a level bar. The reply is the composed `toast` object when a toast surface took it, `ok` when the config turns that source off, or a `warning` when no subscriber is running (a script with an OSD fallback shows the OSD then). Never a notification: nothing enters the center or history, and no focus is taken. |
| `agent status [TEXT...] [--idle-ms N]` | Say that an agent works the desktop and what it does: scoot rings the window it acts on, draws its pointer and shows the text in the bar (see [Show what an agent does](../agents/index.md#show-what-an-agent-does)). It lasts until `agent end`, or until there was no input, action or new status for `--idle-ms` (1000 to 3600000, default 60000): then the marks go, and the next of those brings them back. Looking (`screenshot`, `windows`) does not count. The text becomes one line; past 160 characters it is cut and ends in `...`. Answers [`agent`](#what-the-replies-carry). Wire: `{"type":"agent_status","text":"running the tests","idle_ms":60000}`, both optional. |
| `agent end` | The agent is done: the marks go and scoot forgets it. Answers `agent`, also when there was none. Wire: `{"type":"agent_end"}`. |
| `agent` | Whether an agent works the desktop, what it does and in which window. Answered locked or not. |
| `pointer move X Y` | Move the pointer to logical coordinates. |
| `pointer click X Y [left\|right\|middle\|back\|forward]` | Move, then press and release (default button `left`). |
| `pointer button left\|right\|middle\|back\|forward press\|release` | Half a click, for drags. |
| `pointer scroll DX DY` | Scroll by a delta, sent as a wheel scroll with detents (`pointer scroll 0 15` is exactly one detent), so clients that only count steps see it. It runs [scroll binds](../scoot/keybindings.md#scroll-binds) as a wheel does: a matching bind takes the scroll and no client sees it. It presses no modifier itself, so it fires only a bind with no modifier, or one whose modifier is physically held. |
| `key COMBO` | Press one key combination; see [`type` vs `key`](#type-vs-key). |
| `type TEXT` | Type text on the active keyboard layout, [up to 16,384 characters](./troubleshooting.md#what-the-socket-refuses) at a time. |
| `to-window ID key COMBO \| type TEXT \| click X Y [BUTTON] \| scroll X Y DX DY` | The same input for one window alone, wherever the focus and the pointer are; see [Input for one window](#input-for-one-window). |
| `wait-idle [--quiet-ms N] [--timeout-ms N]` | Block until nothing on screen has redrawn for `--quiet-ms` (default 200), giving up after `--timeout-ms` (default 5000, at most 60000). |
| `subscribe [EVENT...]` | Dedicate this connection to events of the named kinds (`output` when none are named); see [Events](./events.md). |

```sh
scoot msg windows
scoot msg action focus-column left
scoot msg reload
scoot msg reload --wait-wallpaper
scoot msg look-apply linen
scoot msg looks
scoot msg screenshot --out /tmp/shot.png
scoot msg toast clipboard "Screenshot copied"
scoot msg agent status "running the tests"
scoot msg agent end
scoot msg type "hello"
scoot msg to-window 7 type "hello"
scoot msg keyboard
scoot msg locked
scoot msg switcher
scoot msg binds
scoot msg wait-idle --quiet-ms 200
scoot msg subscribe
scoot msg subscribe keyboard
scoot msg subscribe lock
scoot msg subscribe look
scoot msg subscribe global-shortcut
scoot msg subscribe columns
scoot msg settings
scoot msg set touchpad.tap false
scoot msg unset touchpad.tap
scoot msg shortcuts
scoot msg shortcut-bind org.example.recorder toggle-record super+ctrl+r
```

## `type` vs `key`

**`scoot msg type TEXT` types text the way a person would**, on the
session's keyboard layout (`scoot msg keyboard` says which): for each
character it finds the key that carries it and holds the modifiers that
key's level needs (Shift for `A` or `!`, AltGr for a German layout's
`@`), so the client receives the same key and modifier events as from a
real keyboard. `\n` and `\t` send as `Return` and `Tab`.

A character no single keypress produces is typed as its two-key dead-key
sequence from the compose table (`dead_acute` then `e` for `é` on a
German layout). All 95 printable ASCII characters type on each of these
fourteen Latin layouts: `us`, `us(intl)`, `gb`, `de`, `de(neo)`, `fr`,
`fr(oss)`, `es`, `it`, `pt`, `se`, `no`, `dk`, `pl`.

- A character the active layout cannot produce is an error naming it
  (``no key for `é` in this layout``). Plain `us` has no dead keys, so
  `é` is refused there; three-key Compose sequences are never used, and
  nothing switches layouts to find a character. A character reachable
  only through a locking or latching modifier gets its own error
  (``[character] needs a modifier this layout only locks or latches``):
  scoot will not press Caps Lock, since it would stay on afterwards.
- Sequences come from your XCompose file if you have one
  (`$XCOMPOSEFILE`, then `$XDG_CONFIG_HOME/XCompose`, then
  `~/.XCompose`), otherwise from the compositor's locale (`LC_ALL`, then
  `LC_CTYPE`, then `LANG`, else `C`; an empty variable counts as unset).
- The characters before a failure are already typed: the request stops
  at the first character it cannot type.
- Keybindings apply to what it types, as to a real keypress. That
  matters only for a bind with no modifiers, or Shift plus a key; the
  compositor logs a warning when a typed character hits one.

**`scoot msg key COMBO` presses exactly the combination named and holds
exactly the modifiers named.** Name the key as it is with nothing held,
plus the modifiers: `shift+1`, not `exclam`; `shift+a`, not `A`. A key
name the layout carries only above its unmodified level is refused.
Some characters cannot be named as a combination at all (`@` on a German
layout needs AltGr, which `key` has no name for): use `type` for text
and `key` for chords. Modifiers resolve from the active layout, so
whichever key holds Shift, Control, Alt or Super there is the one held.

Keybindings fire on an injected combination as on a real one. One to
avoid from an agent: `key super+escape` is the default lock bind, and
nothing over IPC unlocks the session, so an agent that sends it locks
itself out until someone types the password.

## Input for one window

`scoot msg to-window ID ...` gives keys, text, a click or a scroll to one
window and leaves everything else where it is: the window focus, the
keyboard, the pointer and what you are typing elsewhere. The window can be
behind others, scrolled off the screen or on another workspace.

```sh
scoot msg to-window 7 key ctrl+s
scoot msg to-window 7 type "hello"
scoot msg to-window 7 click 120 40
scoot msg to-window 7 scroll 120 40 0 15
```

`ID` is the `id` in `scoot msg windows`. `X` and `Y` are logical pixels from
the top left corner of that window's `rect`, not from the screen's. On the
wire the input is an object of its own:

```json
{"type":"to_window","window":7,"input":{"type":"key","keys":"ctrl+s"}}
{"type":"to_window","window":7,"input":{"type":"type","text":"hello"}}
{"type":"to_window","window":7,"input":{"type":"click","x":120,"y":40,"button":"left"}}
{"type":"to_window","window":7,"input":{"type":"scroll","x":120,"y":40,"dx":0,"dy":15}}
```

It answers `ok`, and differs from `key`, `type` and `pointer` in this:

- No keybinding runs, and nothing held on your keyboard counts: not Shift,
  not Caps Lock.
- `type` types all of the text or, when it cannot, none of it.
- A menu that it opens stays open while you work elsewhere, and gets the keys
  sent to its window. When you focus the window, it becomes a menu like any
  other. X11 menus differ, see below.
- Copy and paste work, by key and by mouse, and share the one clipboard with
  you. The program may copy for up to 10 seconds after the input.
- A program cannot use it to bring itself to the front. A window that the
  program opens within 10 seconds of the input opens without the focus, and so
  does every window of a program started from it, such as a command typed into
  a terminal. That ends when you click or type in the program yourself. Where
  nothing has the focus, the new window takes it. Two cases still take the
  focus: a command that leaves its session (`setsid -f`), and a program that
  was running already and is only asked for a new window.

It is refused, with an `error` that says why and no input sent, when:

| Case | What to do |
| --- | --- |
| The session is locked. | Wait until it is unlocked. |
| The window is an X11 window and the X server lacks XInput 2.2, XTEST or XKB. Every current `Xwayland` has them. | Focus it, then use `key`, `type` or `pointer`. |
| A mouse button or a pointer lock is held in the same program, or something is being dragged anywhere (clicks and scrolls only). | Try again when it is let go. |
| The window is an X11 window, and you are in another window of the same program (keys and clicks only). | Wait until you are elsewhere, or focus it. |
| The program takes no keyboard, or no pointer. | Use the other one. |
| The program has not read the input it was sent before. | Wait until it is no longer busy. |
| Nothing of the window is at `X` `Y`, or it has shown nothing yet. | Look at its `rect` again. |
| The key has no number in X11 (X11 windows only; some media keys). | Focus it, then use `key`. |
| The text is [too long for one request](./troubleshooting.md#what-the-socket-refuses). | Split it. |

A window that is out of sight gets no new frames to draw, and some programs
(games above all) answer input only when they draw. They catch up when the
window is shown again. A `screenshot` shows only what is on a screen, so read
the result of input to a hidden window by other means, or show the window.

X11 windows (`--xwayland`) take the same input, with a few differences:

- A scroll goes in wheel steps of 15, at least one and at most 100 for each
  direction. Smaller amounts round up to one step.
- A menu or tooltip that it opens in a window out of sight is not drawn, and is
  there when you show the window.
- To an X11 program the input comes from a keyboard and pointer of its own,
  which `xinput` lists as "scoot agent 1" to "scoot agent 6". A program that
  listens to one device only does not hear it.
- In the window you are in yourself, a click comes from your own pointer. The
  program sees it go to the click and come back; on the screen it does not
  move. Such a click is also refused while a button or a pointer lock is held
  in any other X11 program.
- The other windows of the program you are in take only a scroll. Keys and
  clicks for them are refused, since a menu they open would take what you type.
  That includes a dialog that such input opened there: the agent has to focus
  it first.
- While a menu that such input opened is up in the window you are in, it hears
  what you type, as if you had opened it. When you go to another X11 window,
  the menu stays but stops holding the keyboard and the pointer, and so does one
  that opens up to 10 seconds after the input. A letter typed in the moment
  between can be lost. Any other X11 menu that is open then stops too.
- While menus that such input opened are up in six X11 programs, a seventh gets
  nothing, though the answer is `ok`. So does a window when you come to another
  one of its program in the moment after the answer.

## What the replies carry

Every `ok` reply also carries a `locked` field: the session-lock state
it was built under, so an agent typing a password learns from the next
reply that the unlock landed.

Fields an older server may not send are additive: `locked: true`,
`popup_grab: true`, `fullscreen: true`, `maximized: true` and
`floating: true` are always truthful, while `false` means "no, or a
server predating the field". An all-zero `usable` means the same (fall
back to `rect`), a missing `scale` reads as `1.0`, and a missing `gap`
means the server predates it (scoot's default is 12).

**`outputs`**, one entry per output:

| Field | Meaning |
| --- | --- |
| `id` | The output's id, which a window's `output` names. |
| `name` | The DRM connector name under `--tty` (`HDMI-A-1`, `eDP-1`, …); `headless`, `headless-2`, … otherwise. |
| `rect` | The output's full rectangle, in logical pixels. |
| `usable` | The rectangle minus what bars reserve at its edges: where windows go. |
| `scale` | This output's own scale; outputs need not share one (see [`[[outputs]]`](../scoot/outputs.md)). |
| `powered` | `false` while `output-power` (or `wlopm`) has it switched off. A powered-off output takes no screenshots. |
| `live` | `false` while a `--tty` session has lost the display (usually a VT switch that failed to come back; see [VT switching](../scoot/backends.md#hotplug-vt-switching-captures)); a screenshot of it is stale. Always `true` off `--tty`. |
| `modes` | The resolutions `outputs.NAME.mode` can be set to, each with its `width` and `height`, `current` on the one in use and `preferred` on the monitor's own choice. Under `--headless`, common sizes and the one in use. Empty under `--nested`, where the host decides. |
| `gap` | The layout gap in logical pixels (`[layout] gap`): what scootbar's `margin = "gap"` and scootnotify's unset `margin_px` read, so a third-party bar can sit on the same grid. `0` means no gaps. |

**`windows`**, one entry per window, in layout order:

| Field | Meaning |
| --- | --- |
| `id` | The window id: what `action focus-window-id N` takes, and what follows the last dash of an `ext-foreign-toplevel-list-v1` identifier. |
| `app_id` | The app id, or `""` before the app has sent one. Under [`--xwayland`](../scoot/xwayland.md), an X11 window's is its `WM_CLASS` class (`XTerm` for `xterm`), else the instance. |
| `title` | The title, or `""`. An X11 window's is `_NET_WM_NAME`, else `WM_NAME`, cut at any NUL byte. |
| `icon` | The icon name the client set through `xdg-toplevel-icon-v1`, or `null` (also for pixel-buffer icons and every X11 window). |
| `pid` | The process id of the window's client, when known; absent otherwise. A Wayland window's comes from the kernel and cannot be faked; an X11 window's is its own `_NET_WM_PID`. Map a process and its parents to a window with it, as scootnotify does. |
| `output` | The id of the output the window is on. |
| `workspace` | Which workspace of that output it sits on: the index `focus-workspace-index N` and `move-window-to-workspace-index N` take. (Bars see it 1-based over `ext-workspace-v1`.) |
| `adopted` | Whether its workspace was adopted from an unplugged monitor. |
| `origin` | The connector its workspace was adopted from (`"DP-1"`), or `null`. |
| `rect` | Where the window is, in logical pixels: what you click. Normally its whole slot; smaller for a window that draws less than it was given (a fixed-size dialog), or briefly after its slot grows. Open menus can draw outside it. Only the part inside its own output's `rect` is shown and clickable: a click past that edge lands on the neighboring output, or on nothing. A window that is not visible reports its layout position, except one stacked under a fullscreen window in its column, which reports the fullscreen window's frame. |
| `visible` | `false` when the window is scrolled out of view, on an inactive workspace, or hidden behind a fullscreen window (every other window on its output, floating ones included, except its own floating dialogs). Floating fullscreen and maximized windows hide windows too: a focused one hides every other window on its workspace but its own dialogs, and one shown under the focused floating window hides the strip and the floating windows drawn below it. A fullscreen or maximized dialog covering its parent [takes the parent's focus](../scoot/protocols.md#floating-windows), so the `focused` window is never one hidden behind its own dialog. A floating window is also `false` before its first frame, and while it is fullscreen or maximized but not shown. The rules: [fullscreen](../scoot/protocols.md#fullscreen), [maximized](../scoot/protocols.md#maximized). |
| `focused` | Compositor *window* focus, not necessarily where keystrokes go; see [Rules an agent needs](./index.md#rules-an-agent-needs). |
| `popup_grab` | Whether this window's own menu holds the keyboard; see [Rules an agent needs](./index.md#rules-an-agent-needs). |
| `fullscreen` | Whether the window is fullscreen. While it has focus (tiled, while its column is focused), `rect` equals its output's `rect` and every other window on the output is `visible: false` except its own floating dialogs, drawn above it. Focused away, it keeps that size in the strip, beside its neighbors, and may still be partly visible. |
| `maximized` | Whether the window is maximized. While its column is focused, `rect` equals the output's usable area minus the layout gap, and every other tiled window on the output is `visible: false`; a floating one with focus hides every other window on its workspace but its own dialogs. Focused away, it keeps that size in the strip. Fullscreen wins while both hold. |
| `recent` | The window's rank in the focus history: `0` for the most recently focused (the focused one, when one is), `1` for the one before. The `N` that `focus-recent N` takes. Absent past 256 entries. |
| `floating` | Whether the window floats above its workspace's strip: a dialog or fixed-size window, a `[[window_rule]]` match, or `toggle-floating`/`set-floating`. Its `rect` is where it is: where last moved, else centered on its parent or its output, at the size it drew. It takes clicks before every tiled window on its output. |

**`keyboard`**, the seat keyboard's current layout (xkb group):

| Field | Meaning |
| --- | --- |
| `index` | The active group, 0-based: the layout `type` resolves each character in. |
| `name` | The keymap's name for that group (`us` reads `"English (US)"`, `ru` `"Russian"`): what a bar shows. |

The layouts are those of [`[keyboard]`](../scoot/configure.md#keyboard).
[`switch-keyboard-layout`](./actions.md) goes from one to another, as do the
keymap's own toggle keys (`options = "grp:caps_toggle"`).

**`locked`**: `true` while the session is locked, `false` otherwise.
`scoot msg lock` (the `lock` action) locks it by running the
[`[lock] command`](../scoot/configure.md#lock); nothing over IPC unlocks it.

```sh
$ scoot msg locked
{
  "type": "locked",
  "locked": false
}
```

**`agent`**, who works the desktop, the answer to all three `agent`
requests and the [event](./events.md) of that name:

| Field | Meaning |
| --- | --- |
| `state` | `live` while an agent is at work and marked, `idle` once it did nothing for its `idle_ms`, `off` with none. |
| `status` | What it said it does, or `""`. |
| `color` | The color it is marked in, `#rrggbb` or `#rrggbbaa` ([`agent_color`](../scoot/appearance.md)). |
| `window` | The id of the window it acted on last; absent for none. |

There is one agent to a session: a second `agent status` replaces what the
first said. Input counts as the agent's while one is live or idle, whichever
connection sends it, and input sent with no `agent status` before it marks
nothing. A scoot too old for these requests answers with an `error`.

**`settings`**, what can be set and where it is kept:

| Field | Meaning |
| --- | --- |
| `file` | The settings file, or `null` when nothing is saved; `why` then says why. |
| `config` | The config file, which wins over it, or `null`. |
| `nix` | Whether Nix wrote that config file. |
| `trial_ms` | How long what is being tried stays; absent when nothing is. |
| `settings` | One entry per setting, below. |

| Field of an entry | Meaning |
| --- | --- |
| `key`, `value` | As `set` takes them. `value` is `null` where nobody chose and scoot leaves it to the device. |
| `source` | What set it: `default`, `look`, `settings` or `config`. Only `config` cannot be changed with `set`. |
| `kind` | `switch` (`true` or `false`), `whole`, `number`, `numbers` (`[0.5, 1]`), `text`, `color`, `choice`, `mode` (`WxH`) or `position` (`X,Y`). |
| `default` | What it is when nobody chose, or `null`. |
| `choices`, `min`, `max` | What it can be, where that is limited. |

**`binds`**, the live keymap as the compositor uses it:

| Field | Meaning |
| --- | --- |
| `combo` | The combo in canonical spelling: modifiers in `super+shift+ctrl+alt` order, then the xkb keysym name (`super+shift+slash`). |
| `action` | The action string, in the grammar `scoot msg action` and `[binds]` use (`focus-column left`, `spawn foot`; `change-vt 3` for the VT-switch binds, which have no config spelling). |
| `source` | `default` (a built-in bind), `config` (a combo the defaults leave unbound), `config (replaces default: <old action>)`, `config (unbinds default: <old action>)` (`action` names what was removed), or `session (VT switch)` (the `--tty` recovery binds). |
| `repeat` | Whether the bind re-fires while its key is held. Never true on a `default` row. |
| `allow_when_locked` | Whether the bind fires while the session is locked: a `spawn` that says so, or a keyboard layout switch. |

Built-ins come first, then config binds sorted by combo, then
session rows, then one row per default a config unbind removed, so
`--json` is stable from run to run. A second list, `skipped`, holds
every config entry that never made it in, sorted by combo, each with its
`bind` as written, its `value` in TOML form, and its `reason` (a parse
error, a colliding group, or an unbind with nothing to remove).

```sh
$ scoot msg binds --json
{
  "type": "binds",
  "bindings": [
    {
      "combo": "super+h",
      "action": "focus-column left",
      "source": "default",
      "repeat": false,
      "allow_when_locked": false
    }
  ],
  "skipped": []
}
```

**`reloaded`**, the answer to `reload`:

```json
{ "type": "reloaded", "applied": ["layout.gap", "binds"],
  "refused": ["tty.gpu (takes effect on restart: the session already drives its device)"] }
```

- `applied` names the fields re-applied live: layout, output scales and
  `[[outputs]]` modes (a mode change is refused under `--nested`),
  appearance, keybindings, `autostart.commands` when new spawn entries
  started, and `wallpaper` / `wallpaper.command` when the `[wallpaper]`
  section changed (its outcome is in the compositor log). A successful
  reload also drops every live `output-scale` scale, listing each one
  the file disagrees with as `outputs.<name>.scale`.
- `refused` names fields that differed but cannot apply live, each with
  its reason: the restart-only fields, a non-`spawn` autostart entry, a
  spawn entry that failed to start (it stays pending for the next
  reload), an unusable `[[window_rule]]` by its position in the file, or
  a `[wallpaper]` section with a problem (an unknown key inside it
  included). A `[wallpaper.times]` value that is not `HH:MM`, or times
  out of order, is refused as `wallpaper.times` while the rest of the
  section applies with the default times. Under a look, a `[wallpaper]`
  key that is misspelled or of the wrong type, with no usable key beside
  it, is refused by name (`wallpaper` or `wallpaper.times`) and the
  look's wallpaper keeps showing. Window rules and `[wallpaper]` problems
  are refused on every reload that finds them.
- Both lists name only fields that *differed*, so two empty lists mean
  the reload changed nothing.
- `shadowed` names the file keys that override the active look, and
  `invalid` the ones whose bad values fell back to it.
- A file that cannot load or validate answers `error` instead, with the
  running config and live scales untouched (`scoot msg` exits
  non-zero).

`reload --look` (`{"type":"reload_look"}`) re-reads only the look layer,
under the file as it last loaded: appearance and wallpaper change,
pending edits to the file wait, no autostart entry spawns and no bind
changes, so a half-written file cannot make it fail. Its reply carries
`"scope":"look"`; a plain reload has no `scope`.

A reload that takes in a look whose `[wallpaper]` animates also carries
`fade`, the timing the window chrome cross-fades over:

```json
{"type":"reloaded","applied":["appearance.focus_ring_active_color"],"refused":[],"scope":"look","fade":{"duration_ms":500,"easing":"ease-out"}}
```

It is present on every `--look` reload of such a look, and on a plain
reload only when the look layer itself changed. It is absent when the
change lands at once (`transition = "none"`, no wallpaper, or no look).
`easing` is `linear`, `ease-in`, `ease-out`, `ease-in-out` or `smooth`;
treat an unknown one as `ease-out`.

`reload --wait-wallpaper` (`{"type":"reload_wait_wallpaper"}`) runs a
plain reload but holds its `reloaded` reply until the wallpaper change
lands. Past 30 s, plus the longest `duration-ms` of any `[wallpaper]`
transition, it answers anyway with one extra `refused` entry
(`wallpaper (timed out waiting for the wallpaper run; handed over, exit
unwaited-on)`). With no wallpaper change in flight, or on an `error`, it
answers at once. `SIGHUP` reloads never wait.

An older compositor answers `reload --look` and `--wait-wallpaper` with
an ordinary `error`, never a plain reload.

**`look_applied`**, the answer to `look-apply`:

```json
{ "type": "look_applied", "name": "afterglow",
  "applied": ["compositor"], "refused": [],
  "shadowed": ["appearance.focus_ring_active_color"] }
```

- `name` is the look now active. A retired name (`hearth`) applies
  the look that replaced it, and `name` is that look.
- `applied` lists the apps reloaded, in order (`compositor`,
  `bar <display>`, …).
- `shadowed` lists every user-file key that overrides a look token.
- `refused` is always empty: a refusal fails the swap and answers
  `error` instead, naming the rollback.

The reply arrives when the swap has landed, with the focus ring,
background and cursor on screen. The wallpaper follows through scootbg
and is not waited on, so screenshot after `wait-idle` to see it. Only
one swap runs at a time.

A timed preview (`{"type":"look_apply","name":"afterglow","for_ms":20000}`
on the raw socket; `scoot msg` always sends a lasting swap) swaps back
when the hold expires, unless a newer choice was made meanwhile. `0`
holds nothing (a lasting swap). A restart drops a pending revert and
keeps the swap.

**`looks`**, the answer to `looks`: the catalog (`looks`, one entry per
look with `name`, `title`, `polarity`, `origin` and `source`), the
active look's name (`active`, or `null` with no recorded choice), and
the session's state directory (`state_dir`).

```json
{ "type": "looks", "active": "afterglow",
  "state_dir": "/run/user/1000/scoot-look-wayland-1",
  "looks": [{ "name": "afterglow", "title": "Afterglow",
    "polarity": "dark", "origin": "shipped",
    "source": "/prefix/share/scoot/looks/afterglow" }] }
```

A request an older server does not know is answered with an ordinary
`error`, and the server keeps serving. `reload` needs protocol 3,
`binds` 9, and `look-apply` and `looks` 12; `output-power`,
`output-scale` and the `reload` flags came without a protocol change, so
an older server's `error` is the only sign.
