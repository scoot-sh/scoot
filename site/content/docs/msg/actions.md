---
title: Actions
description: "Every layout action with arguments: focus, move, fullscreen, floating, spawn, and the keymap."
url: /msg/actions/
sidebar_label: "Actions"
order: 3
---

Every layout action and its arguments. One grammar serves
`scoot msg action`, config `[binds]` values and `[autostart]` entries.

## Actions

```text
focus-column|move-column|consume-or-expel   left|right
focus-window|move-window                    up|down
focus-workspace|move-window-to-workspace    up|down
focus-recent N | switcher next|prev|next-same-app|prev-same-app|cancel | switcher commit [ID]
focus-window-id ID | focus-workspace-index N [--output ID] | move-window-to-workspace-index N | focus-output ID | move-window-to-output ID | focus-output-index N | move-window-to-output-index N | focus-output-left | focus-output-right | move-window-to-output-left | move-window-to-output-right | cycle-column-width | set-column-width N | scroll-view-to-column N | toggle-fullscreen | set-fullscreen ID on|off | toggle-maximize | set-maximized ID on|off | close | spawn COMMAND... | show-keymap | lock | quit
switch-keyboard-layout next|prev | switch-keyboard-layout-index N
toggle-floating | set-floating ID on|off | toggle-floating-focus
move-floating ID X Y | resize-floating ID WIDTH HEIGHT
```

Every action except `lock` is refused while the session is locked. An action naming
an unknown id, or an index out of range, does nothing and answers `ok`.
A `focus-window-id` that misses also leaves the keyboard where it was
(see [the focus rules](./index.md#rules-an-agent-needs)). One that names a
window covered by its own fullscreen or maximized dialog focuses that
dialog instead ([covering dialogs](../scoot/protocols.md#floating-windows)).
Indexes are 0-based throughout.

**Quit.** `quit` ends the session at once: every program closes and
nothing asks back. Only the keybinding asks first
([Quit asks first](../scoot/keybindings.md#quit-asks-first)). Keys sent
with `scoot msg key` count as that keybinding, so send `scoot msg key
Return` after them, or send this action instead. Until you answer, text
from `scoot msg type` answers too: a line break quits, and any other first
character is taken as "no". Keys and text you send do not answer a
question the user's own keys asked; a click does, and keeps the session.

**Workspaces.** `focus-workspace-index N` and
`move-window-to-workspace-index N` take a workspace index on the focused
output. With `--output ID`, `focus-workspace-index N` switches that
output's workspace instead, which is what a per-output bar's workspace
buttons send; it also moves keyboard focus to that output, even when the
workspace is already active. On the wire:
`{"action":"focus_output_workspace_index","output":2,"index":1}`.

**Columns.** `set-column-width N` picks the Nth entry of the session's
`[layout] column_widths`. `scroll-view-to-column N` focuses the Nth
column in strip order and scrolls its left edge to the usable edge;
with a floating window focused it leaves the floating layer, like
`focus-window-id`. On the wire:
`{"action":"scroll_view_to_column","index":2}`.

**Outputs.** `focus-output ID` and `move-window-to-output ID` take the
output id `scoot msg outputs` reports (stable for the session, never
reused). `focus-output-index N` and `move-window-to-output-index N` take
a position in the output list in creation order instead, so they keep
reaching a monitor that was unplugged and plugged back in under a fresh
id. `focus-output-left`, `focus-output-right`,
`move-window-to-output-left` and `move-window-to-output-right` step to
the neighboring output in geometry order (x, then y), wrapping around;
they are what the default `Super+comma` / `Super+period` binds send (see
[Moving across outputs](../scoot/outputs.md#moving-across-outputs)). A
move carries the focused window to the target output's active workspace
and follows it there. On the wire:
`{"action":"focus_output_index","index":1}`,
`move_focused_window_to_output_index` for
`move-window-to-output-index`,
`{"action":"focus_output_direction","direction":"left"}` and
`{"action":"move_window_to_output_direction","direction":"right"}`.

**Fullscreen and maximize.** `toggle-fullscreen` flips the focused
window in and out of fullscreen (`Super+f`). `toggle-maximize` flips it
in and out of maximized (`Super+m`): it fills the output's usable area
with the bar visible, instead of the whole output. `set-fullscreen ID
on|off` and `set-maximized ID on|off` set one window's state by id,
idempotently, without moving focus, except when the change makes a
dialog cover its focused parent: making the dialog fullscreen, or
maximized while the parent is not fullscreen, and taking a fullscreen
parent out of fullscreen under its maximized dialog all move focus to the
dialog ([covering dialogs](../scoot/protocols.md#floating-windows)). A window whose column is not
focused takes the state but covers the screen only once its column is
focused, and a window stacked under another in its column is left
alone. Fullscreen wins while both hold: leaving fullscreen returns to
maximized (see [Keybindings](../scoot/keybindings.md)). On the wire:
`{"action":"toggle_maximize"}` and
`{"action":"set_maximized","id":7,"maximized":true}`.

**Floating.** `toggle-floating` floats the focused window above its
workspace's strip, or puts it back as a column right of the strip's
focused one (`Super+Shift+Space`). `set-floating ID on|off` does the
same to one window by id, idempotently, without moving focus, except that
floating a focused fullscreen window ends its fullscreen, so a maximized
dialog of it then covers it and takes the focus
([covering dialogs](../scoot/protocols.md#floating-windows)).
`toggle-floating-focus` moves focus between the focused workspace's
floating windows and its strip (`Super+Space`). With a floating window
focused, `focus-column` returns to the strip, `focus-window` cycles the
floating windows (from a dialog covering the strip's focused window, both
step past it instead: [covering dialogs](../scoot/protocols.md#floating-windows)), and `move-column`, `move-window`, `consume-or-expel`,
`cycle-column-width` and `set-column-width` do nothing (see
[Windows](../scoot/windows.md)).

`move-floating ID X Y` puts a floating window's top-left corner at `X`,
`Y`, in the global logical coordinates `windows` reports `rect` in,
clamped inside the usable area of the output it lands on; a position
over another output moves the window to that output's active workspace.
`resize-floating ID WIDTH HEIGHT` asks a floating window for that size,
keeping its top-left corner, clamped to the window's own minimum and
maximum, to the room left in the usable area, and to at least 1. The
window draws the new size when it answers, so `windows` reports it a
frame or so later (`wait-idle` first when that matters). The window
stays where it was put until something moves it (its output changing
size re-centers it). Both do nothing for a
tiled, fullscreen or maximized window. On the wire:
`{"action":"move_floating","id":7,"x":10,"y":12}` and
`{"action":"resize_floating","id":7,"width":640,"height":480}` (a
negative size is a decode error).

**Recent windows.** `focus-recent N` switches to the window at rank `N`
of the focus history, the `recent` field `windows` reports: `1` is the
previous window, `0` the most recent one. Like `focus-window-id` it
switches workspace and output to reach the window. On the wire:
`{"action":"focus_recent","n":1}`.

**The window switcher.** `switcher STEP` drives the
window switcher without a keyboard, the way <kbd>Alt</kbd>+<kbd>Tab</kbd>
does (see [Windows](../scoot/windows.md#window-switcher)). `next` opens
it on the previous window, or moves the selection on; `prev` opens it on
the oldest window, or moves back. `next-same-app` and `prev-same-app` do
the same, but open it with only the windows that have the focused window's
app id. `commit` switches to the selected
window and closes it; `cancel` closes it without switching.
`commit ID` switches to window `ID` instead, which must be in the open
switcher. A switcher opened here shows at once and stays open until
`commit` or `cancel`, until the user presses a key that closes it, or
for 10 seconds with no `switcher` action, when it cancels. A user who
presses a switcher key with a modifier held takes it over, and it
switches when that modifier comes up. `commit` with no switcher open, or
an `ID` not in it, is refused with an `error`; `next` with no window to
cycle, or `next-same-app` with no window focused, opens nothing and answers `ok`. Follow it with `scoot msg
switcher` or the `switcher` [event](./events.md). On the wire:
`{"action":"switcher","step":"next"}`,
`{"action":"switcher","step":"next_same_app"}`,
`{"action":"switcher","step":"commit","window":7}`.

**Spawn and the keymap.** `spawn` splits its command on whitespace and
runs it without a shell, so an argument containing a space cannot be
expressed. `show-keymap` opens the live keymap the way the default
`Super+Shift+/` bind does: a terminal running `scoot msg binds` in a
pager. The terminal is `xdg-terminal-exec` when it is on `PATH`, else
the `Super+Return` bind's when that bind is a `spawn`, else `foot`;
without `less` it prints plainly and waits for Enter. It never repeats,
even when a bind asks it to. On the wire: `{"action":"show_keymap"}`.

**Keyboard layouts.** `switch-keyboard-layout next` and `prev` step through
the layouts of [`[keyboard] layout`](../scoot/configure.md#keyboard) and
wrap around; with one layout they do nothing and answer `ok`.
`switch-keyboard-layout-index N` goes to layout `N`; one that is not there
is refused with an `error`. `scoot msg keyboard` says which is active, and
`type` types on that one. On the wire:
`{"action":"switch_keyboard_layout","step":"next"}` and
`{"action":"switch_keyboard_layout_index","index":1}`.

**Lock.** `lock` runs the `[lock] command`, scootlock unless the config
names another ([Lock](../scoot/configure.md#lock)), like the default
`Super+Escape` bind. While the session is locked it does nothing and
answers `ok`, unless the locker has died (the red screen): then it starts
the command again to take the lock over. A command that does not start
answers `error`. `scoot msg lock --wait` waits until the session is locked
([Requests](./requests.md#requests)). On the wire: `{"action":"lock"}`.

See also [Requests](./requests.md).
