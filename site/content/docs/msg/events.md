---
title: Events
description: "Subscribe to output, keyboard, workspace, lock, look, global-shortcut, columns, switcher, accessibility, toast and agent events over IPC."
url: /msg/events/
sidebar_label: "Events"
order: 4
---

Subscribe instead of polling: dedicate a connection to the event stream
for outputs, keyboard layouts, workspaces, the session lock, the active
look, portal global shortcuts, each output's columns, the window
switcher, the accessibility settings, scoot's own toasts and what an agent
does.

## Events

`subscribe` names the event kinds it wants: `output`, `keyboard`,
`workspace`, `lock`, `look`, `global-shortcut`, `columns`, `switcher`,
`accessibility`, `toast`, `agent`. `scoot msg subscribe` with no names sends `output`; an
empty `events` list on the raw socket is refused. The reply echoes the
subscription, and afterwards that connection carries events until the
session ends:

```sh
$ scoot msg subscribe
{"type":"subscribed","events":["output"]}
{"type":"output_removed","output":2,"name":"DP-1","adopter":1,"adopted_start":2,"adopted_count":2,"adopter_prev_active":0,"adopter_active":2,"origin":"DP-1"}
{"type":"output_added","output":3,"name":"DP-1","width":3840,"height":2160,"scale":1.5}
{"type":"output_restored","output":3,"name":"DP-1","adopter":1,"adopted_start":2,"adopted_count":2,"adopter_prev_active":2,"adopter_active":0,"origin":"DP-1","moved":3}
{"type":"output_changed","output":1,"name":"DP-1","width":2952,"height":1660,"scale":1.5}
$ scoot msg subscribe keyboard
{"type":"subscribed","events":["keyboard"]}
{"type":"keyboard_changed","name":"Russian","index":1}
$ scoot msg subscribe workspace
{"type":"subscribed","events":["workspace"]}
{"type":"workspaces","output":1,"name":"DP-1","active":0,"counts":[2,0,1]}
$ scoot msg subscribe columns
{"type":"subscribed","events":["columns"]}
{"type":"columns","output":1,"name":"DP-1","workspace":0,"focused":1,"view_x":0,"view_width":1888,"columns":[{"x":0,"width":620,"windows":1,"window":4,"app_id":"foot"},{"x":636,"width":1252,"windows":2,"window":7,"app_id":"org.mozilla.firefox"}]}
$ scoot msg subscribe switcher
{"type":"subscribed","events":["switcher"]}
{"type":"switcher","cycle":0,"open":false,"visible":false}
{"type":"switcher","cycle":1,"open":true,"visible":false,"output":1,"output_name":"DP-1","selected":1,"selected_id":4,"windows":[{"id":7,"app_id":"foot","title":"zsh","output":1,"workspace":0,"column":1,"columns":2,"floating":false,"fullscreen":false,"ring":"#ff8a65"},{"id":4,"app_id":"firefox","title":"News","output":1,"workspace":0,"column":0,"columns":2,"floating":false,"fullscreen":false,"ring":"#f0846a"}]}
{"type":"switcher","cycle":1,"open":true,"visible":true,"selected":1,"selected_id":4}
{"type":"switcher","cycle":1,"open":false,"visible":false,"committed":4}
$ scoot msg subscribe accessibility
{"type":"subscribed","events":["accessibility"]}
{"type":"accessibility","reduce_transparency":false,"reduce_motion":false}
$ scoot msg subscribe lock
{"type":"subscribed","events":["lock"]}
{"type":"lock_changed","locked":true}
$ scoot msg subscribe look
{"type":"subscribed","events":["look"]}
{"type":"look_changed","name":"afterglow","source_hash":"9f2c"}
$ scoot msg subscribe toast
{"type":"subscribed","events":["toast"]}
{"type":"toast","source":"clipboard","message":"Screenshot copied","muted":false,"position":"top_right","duration_ms":2200}
$ scoot msg subscribe agent
{"type":"subscribed","events":["agent"]}
{"type":"agent","state":"off","status":"","color":"#a99bff"}
{"type":"agent","state":"live","status":"running the tests","color":"#a99bff","window":4}
$ scoot msg subscribe global-shortcut
{"type":"subscribed","events":["global_shortcut"]}
{"type":"shortcut_activated","app_id":"org.example.recorder","shortcut_id":"toggle-record","timestamp_ms":4242}
{"type":"shortcuts_changed"}
```

`scoot msg subscribe` prints the reply, then one compact JSON object per
line per event, until killed or the connection ends. It exits 0 at a
clean end of stream; run it again to resubscribe.

- **A subscribed connection serves no further requests.** Any other
  request on it is refused. Open another connection for requests.
- **Filtering is by kind, not by field.** The server sends every event
  of the subscribed kinds; the client filters or debounces further.
- **Most subscriptions start silent.** Read a baseline first, then apply
  events after it: `outputs` for `output`, `keyboard` for `keyboard`,
  `windows` for `workspace`, `locked` for `lock`, `shortcuts` for
  `global-shortcut`. `columns`, `switcher`, `accessibility` and `agent` start with
  the current state instead; `toast` starts silent (a toast is an event,
  never state). A `look` subscription has no baseline: the
  current look is whatever the last `look_changed` said.
- **A subscriber that stops reading is disconnected**, past 1 MiB of
  queued events or with no byte leaving for the socket's stall window
  (see [IPC troubleshooting](./troubleshooting.md#what-the-socket-refuses)).
  The compositor never waits for a subscriber.

**`output_added`**: an output was added: a monitor plugged in (or back
in) under `--tty`, on every add. A replug that brings windows back sends
`output_added` first and `output_restored` after it, so "the connected
set changed" is `output_added` plus `output_removed`. It is sent once
the output is laid out, so an `outputs` query after it lists the output.
`--headless` adds its outputs at startup only, so it never sends one.

| Field | Meaning |
| --- | --- |
| `output` | The new output's id, as `outputs` reports it: a fresh one on every add. |
| `name` | Its connector name (`DP-1` under `--tty`, `headless-2` otherwise), as `outputs` names it. |
| `width` / `height` | The framebuffer size in physical pixels. |
| `scale` | The scale it came up at: its live `output-scale` scale, else the config file's. |

**`output_removed`**: an output was removed and its workspaces adopted.
A monitor going to standby sends one too, and waking it an
`output_added` (plus an `output_restored` when it held windows).

| Field | Meaning |
| --- | --- |
| `output` | The removed output's id, as `outputs` reported it. |
| `name` | Its connector name: the identity a later restore matches on. |
| `adopter` | The output that adopted its workspaces, or `null` when none did. |
| `adopted_start` / `adopted_count` | The adopted block on the adopter: the workspace index it starts at, in the post-removal list, and how many workspaces it holds (0 when the removed output held no windows). |
| `adopter_prev_active` / `adopter_active` | The adopter's active workspace before and after the removal: where it was already looking, or the adopted workspace it switched to when focus was on the removed output. `null` with no live adopter. |
| `origin` | The connector the adopted workspaces are tagged as coming from (`DP-1`), which bars show and `windows` reports. `null` when nothing was adopted. |

**`output_restored`**: an output came back under a matching identity,
with a fresh `output` id (ids are stable for the session, not across
unplugs). It has the fields of `output_removed`, plus `moved`: how many
still-open windows went back (windows moved by hand or closed in between
stay where they are).

`adopter` is the output that held the windows until now. That is the one
`output_removed` named, unless it was unplugged too: then it is the one
that took them over from it, and they still go back. `adopted_start` is
where they started on that output just before the restore.

`adopter_prev_active` / `adopter_active` are the adopter's view before
and after the restore. It returns to its earlier view only when the
focused window went home or the workspace it shows emptied. Otherwise it
stays on the same workspace, whose index drops by the adopted workspaces
before it that went home. Both are `null` when no output holds any of the
windows and the one that adopted them is gone; then nothing moved.

**`output_changed`**: an output's mode changed in place, keeping its
connector and scale: a `--tty` monitor offering a new mode (a VM window
moving between displays of different densities), or a `--nested` host
window resized. Nothing is adopted or moved. It fires once per applied
resize, after the windows are laid out at the new size, never on
standby. A script watching density recomputes the scale it wants from
`width` / `height` and applies it with `output-scale` or a config
reload.

| Field | Meaning |
| --- | --- |
| `output` | The output's id, as `outputs` reports it. |
| `name` | Its connector name, as `outputs` names it. |
| `width` / `height` | The new framebuffer size in physical pixels. |
| `scale` | The scale the output keeps running at. |

**`keyboard_changed`**: the seat keyboard's effective layout (xkb group)
changed: the same `name` and `index` the `keyboard` query answers with.
It fires once per switch, never per keypress. Nothing over IPC switches
the layout; it moves only through the keymap's own toggle keys (from the
`XKB_DEFAULT_OPTIONS` the session started with).

**`workspaces`**: one output's workspace occupancy changed, as a full
snapshot, so a subscriber that missed one is never wrong. A bar's
workspace module draws from it without polling `windows`.

| Field | Meaning |
| --- | --- |
| `output` | The output's id, as `outputs` reports it. |
| `name` | Its connector name, as `outputs` names it. |
| `active` | The output's active workspace: the index `focus-workspace-index N` takes. |
| `counts` | One entry per workspace, in order: how many windows sit on it (`counts[i] > 0` is the occupied flag a bar draws). |

One event per output whose snapshot moved: a window opened, closed or
moved between workspaces, the active workspace switched, or an output
was added (a removed output sends only its `output_removed`). At most
one per output per frame. The baseline is `windows`: the counts are the
histogram of each window's `workspace` on its `output`.

**`columns`**: one output's active strip changed: the columns of its
active workspace, as a full snapshot. A bar's [column
minimap](../scootbar/modules.md#column-minimap) draws from it.

| Field | Meaning |
| --- | --- |
| `output` | The output's id, as `outputs` reports it. |
| `name` | Its connector name, as `outputs` names it (and `wl_output.name`). |
| `workspace` | The output's active workspace: the one these columns are on. |
| `focused` | The focused column's index into `columns`, `null` with no columns. While a floating window has the keyboard, it is the column focus returns to. |
| `view_x` | The scroll offset: the strip coordinate at the view's left edge. |
| `view_width` | The view's width: the output's usable width less the layout gap at each side. |
| `columns` | Left to right, each `{x, width, windows, window, app_id}`: the left edge in strip coordinates (the first column at 0), the width in logical pixels (the whole output's while its window is fullscreen), how many windows it stacks, its focused window's id (`focus-window-id` with it focuses the column), and that window's `app_id` (empty when it set none). |

One event per output whose snapshot moved: a column opened, closed,
moved, resized or restacked, its focused window's app id changed, focus
moved to another column, the strip scrolled, the active workspace
switched, or the usable area changed. At most one per output per frame,
and nothing when a change reverts within the frame. A subscription
starts with every output's snapshot, sent just after the `subscribed`
reply (subscribers already listening receive that round too). A removed
output sends nothing here.

**`agent`**: an agent started, changed what it does, went idle, came back,
ended, or acts on another window, as one snapshot: the fields of the
[`agent` reply](./requests.md#what-the-replies-carry). A look that brings
another agent color sends it too. A subscription starts with the current
snapshot. Pointer moves within a window send nothing. The bar's [agent
chip](../scootbar/modules.md#agent) draws from it.

<a id="accessibility"></a>
**`accessibility`**: the session's
[`[accessibility]`](../scoot/configure.md#accessibility) settings, as one
snapshot. A subscription starts with the current snapshot; after that
one comes only when a reload changes a value. scoot's own apps follow it,
and a widget of yours can too.

| Field | Meaning |
| --- | --- |
| `reduce_transparency` | `[accessibility] reduce-transparency`: frosted and translucent floating surfaces draw opaque. |
| `reduce_motion` | `[accessibility] reduce-motion`: nothing moves or fades by itself; draw the end state at once. |

Read a missing key as `false`; fields may be added. A scoot too old for
this kind answers the subscription with an error, which a client should
read as all off.

**`lock_changed`**: the session locked or unlocked: the same `locked`
flag the `locked` query answers with. It fires once per transition: a
refused lock, or a takeover of an already-locked session, sends nothing.
`scoot msg lock` locks the session by running the `[lock] command`;
nothing over IPC unlocks it.

**`look_changed`**: the active look layer changed: the look's `name`
(`null` when the layer went away) and its `source_hash`. It fires once
per change, on a reload; a reload that changes nothing sends nothing.

**`switcher`**: the window switcher (<kbd>Alt</kbd>+<kbd>Tab</kbd>, see
[Windows](../scoot/windows.md#window-switcher)) opened, moved its
selection, became visible, lost a window, or closed. A subscription
starts with the current state, list included, so a client started
mid-switch draws at once. The `switcher` request answers with the same
object.

| Field | Meaning |
| --- | --- |
| `cycle` | A new number each time a switcher opens (`0` before any has): tell a new switcher from the last by this. |
| `open` | Whether a switcher is open. |
| `visible` | Whether its UI should be on screen. A switcher opened by a key shows only after 130 ms, so a quick tap never flashes; one opened over IPC shows at once. |
| `output`, `output_name` | The output it opened on (the focused output), by id and connector name. Sent with `windows`; absent from a step and when closed. |
| `selected`, `selected_id` | The selected window's position in `windows` and its id; absent when closed. |
| `windows` | The windows it cycles through, most recently focused first, at most 64. Sent when the list is new or changed. A step (the selection moving, or the switcher becoming visible) carries only `cycle`, `open`, `visible`, `selected` and `selected_id`: keep the list and output you last got. |
| `committed` | On the event that closes a switcher: the window it switched to; absent for a cancel. |

Each window carries `id`, `app_id`, `title` (cut to 256 bytes),
`output`, `workspace`, `column` (its index in that workspace's strip;
absent for a floating window), `columns` (how many columns that strip
has), `floating`, `fullscreen`, and `ring`: the `#rrggbb` color of the
window's focus ring, to ring the selected card with.

**`shortcut_activated` / `shortcut_deactivated`**: a portal global
shortcut's chord was pressed / released: `app_id` and `shortcut_id` name
the registration, `timestamp_ms` is the compositor clock when the key
was caught. Compositor binds always win, so a chord the live keymap
holds never produces these; nothing fires while locked, and key repeat
never re-fires. **`shortcuts_changed`**: the registered set changed
(register, unregister, bind, unbind, reload, a registrant
disconnecting): list `shortcuts` again for the new state.

### Protocol versions

`scoot msg version` reports the IPC protocol of the running compositor.
Each kind needs at least:

| Protocol | Adds |
| --- | --- |
| 5 | `subscribe`: `output_removed`, `output_restored`, `output_changed` |
| 6 | the `keyboard` kind |
| 7 | the `workspace` kind |
| 8 | the `lock` kind |
| 10 | `output_added` on the `output` kind (an `output` subscriber built against 9 or older fails to decode it) |
| 11 | the `look` kind |
| 13 | the `global-shortcut` kind |
| 14 | the `columns` kind |
| 15 | each column's `app_id` (empty from an older server) |
| 16 | the `switcher` kind |
| 17 | the `accessibility` kind |

An unknown kind in a `subscribe` is answered with an ordinary `error`,
so an older server meets a newer subscriber with an error, not a
disconnect. `scoot msg` from the same build as the session is always in
step.

**`toast`**: a brief, history-free confirmation scoot just produced (a
screenshot saved or copied, a reload with a warning, a look change) or a
script asked for with [`toast`](./requests.md#requests). It is not a
notification: nothing is stored and nothing enters the center. A shell app
draws it on the configured corner; the config lives in scoot's
[`[toast]`](../scoot/configure.md#toasts).

| Field | Meaning |
| --- | --- |
| `source` | What produced it: `screenshot`, `clipboard`, `reload`, `look`, `volume`, `brightness`, `microphone`, or a custom name. The drawer colors its dot from it. |
| `message` | The one line to draw, already composed and bounded (control characters become spaces, long lines end in `...`). |
| `value` / `max` | A level to draw as a thin bar, when present; `max` is never 0. Absent means a plain line. |
| `muted` | The level is muted: the bar draws quiet. The line says it too, so color never carries the meaning alone. |
| `position` | `top_right` (the default), `top_left`, `bottom_right` or `bottom_left`. |
| `duration_ms` | How long it holds, `500` to `10000`. |
