---
title: Agents
description: "Set up a machine for agent-driven use — headless sessions, IPC, screenshots, and the llms.txt sets."
url: /agents/
sidebar_label: "Agents"
order: 1
section_title: "Agents & webtop"
section_order: 12
section_hint: "Run it without a screen"
section_group: "More"
---

The stack an agent needs: a headless session with no display, the IPC
socket to drive it, screenshots to see it, and this documentation as
plain Markdown.

## The loop

```sh
scoot --headless --outputs 2 -- foot &
scoot msg windows
scoot msg screenshot --out /tmp/shot.png
```

`--headless` renders into a framebuffer with no display. `scoot msg` is
the control client; it also builds on macOS to drive a compositor in a
VM. `windows` answers every window's id, app id, title, output,
workspace and rectangle; `screenshot` answers the output's own pixels. Then act: `scoot msg action focus-column left`, `scoot msg
pointer click X Y`, `scoot msg type "hello"`, `scoot msg key
super+Return`.

Read [Drive scoot over IPC](../msg/index.md) for the socket, then
the rules that keep automation honest:

- [Rules an agent needs](../msg/index.md#rules-an-agent-needs): window focus vs keyboard focus, the `popup_grab` rule, physical-vs-logical conversion, pointer locks, `wait-idle` pacing.
- [Screenshots](../msg/screenshots.md): capture reproducibly, the pointer, retry rules.
- [What the socket refuses](../msg/troubleshooting.md): the ten bounds, paced captures, connection limits.
- [Events](../msg/events.md): subscribe instead of polling.

`wait-idle` is the pacing primitive: block until nothing has redrawn
for `--quiet-ms` (default 200 ms) before screenshotting or typing.

## Work beside a person

`key`, `type` and `pointer` act where the focus and the pointer are, so they
get in the way of somebody who uses the same desktop.
[`to-window`](../msg/requests.md#input-for-one-window) gives input to one
window and moves neither:

```sh
id=$(scoot msg windows | jq '.windows[] | select(.app_id == "foot") | .id' | head -1)
scoot msg to-window "$id" type "cargo test"
scoot msg to-window "$id" key Return
```

The window can be on another workspace. To look at it with a `screenshot`, it
has to be on a screen.

## Show what an agent does

Someone who shares the desktop with an agent, or watches it, should see that
it is there. Say so before the first input, and again whenever the work
changes:

```sh
scoot msg agent status "running the tests"
scoot msg pointer click 400 300
scoot msg type "cargo test"
scoot msg agent end
```

From the first line to the last, scoot marks the agent in one color, the
look's (`palette.agent`) or your own
[`agent_color`](../scoot/appearance.md):

- **A ring and glow** on the window it acts on: the one under the pointer for
  pointer input, the focused one for `type`, `key` and actions, the named one
  for `to-window`. A fullscreen window has no ring.
- **A pointer** where it last put the pointer. Yours is hidden while the two
  are in the same place, and comes back as soon as you move the mouse.
- **A chip in the bar** with the status text ([agent](../scootbar/modules.md#agent)).

An agent that stops without `agent end` is not marked for long: after 60
seconds without input or a new status the marks go, and its next input brings
them back. Screenshots and queries do not count, so an agent that only looks
for longer sends its status again. Set the time with `--idle-ms N`. Nothing is marked on the lock
screen.

The marks only show; they allow and refuse nothing. Input without a status
works as ever and is not marked. [Screenshots](../msg/screenshots.md) show
them as they are on the screen; `--no-cursor` leaves the agent's pointer out.
A Wayland screen recorder always has it in its picture, also when asked to
leave the cursor out.

## Launch apps without screenshots

`scootlaunch --list --json`, `--query TEXT --json` and
`--run-id ID [--action A]` need no compositor connection. They use
the same index, ranking and spawn path as the panel, headless. An agent in a
VM enumerates and launches apps over SSH with `WAYLAND_DISPLAY` set,
then sees the result through `windows`.

```sh
scootlaunch --list --json | jq '.[] | {id, name}'
scootlaunch --query "fire" --json | jq '.[0] | {id, name}'
scootlaunch --run-id org.mozilla.firefox.desktop
scoot msg windows | jq '.windows[] | {app_id, title}'
```

`--run-id` prints one JSON object and exits 0, or prints an error
object (`invalid-id`, `unknown-id`, `ambiguous-id`,
`invalid-action`, `unknown-action`, `launch-failed`) and exits 1. The
full schema, the exit codes and the troubleshooting boxes are in the
[launcher CLI reference](../scootlaunch/cli.md#run-one-entry-headlessly).

## Wait for a notification

`scootnotify msg wait` blocks until a notification matches, so an agent
learns that a download finished or mail arrived without taking
screenshots in a loop. It asks the running
[notification daemon](../scootnotify/index.md), whose socket is found
through `XDG_RUNTIME_DIR` and `WAYLAND_DISPLAY`; set both over SSH.

```sh
if note=$(scootnotify msg wait --app Thunderbird --summary-contains "New mail" --timeout 60); then
  printf '%s\n' "$note"
else
  scootnotify msg history   # held notifications, while history keeps them
fi
```

`--app` is the exact app name and `--summary-contains` a substring of
the summary, both case-sensitive. A match prints one line of
[JSON](../scootnotify/cli.md#the-json-view).

| Exit | Meaning |
|---|---|
| 0 | A notification matched; its JSON is on stdout. |
| 1 | No match: `--timeout` passed (30 s by default), no daemon is running, or the daemon refused or ended the wait (at most 4 subscribers, each pending wait being one). stderr says which. |
| 2 | Bad flag or value, including a `--timeout` over 31536000 (a year). |

- A notification already on screen matches at once, however old. With
  several, the first in `msg list` order is printed. An app updating its
  notification (a progress bar reaching 100%) can match too.
- A match stays live until it expires or is closed (critical ones do not
  expire by default), so the next wait can match it again.
  `msg dismiss ID` clears it, for the person at the desk too: it counts
  as read and its actions are gone.
- One that expired or was dismissed before the wait started does not
  match. For a short-lived one, start the wait before the action:

  ```sh
  scootnotify msg wait --app Firefox --summary-contains "Download complete" --timeout 120 &
  waiting=$!
  scoot msg pointer click 640 480   # whatever starts the download
  wait "$waiting"
  ```

- A notification held back never matches: low urgency (by default),
  do-not-disturb, a rule with `hide`, or a sender over its rate limit.
  Turning do-not-disturb off does not release it. A timeout does not
  prove nothing was sent. Check `msg history`, but it holds only the
  newest [`history_max`](../scootnotify/configure.md#history) entries (64
  by default), is emptied by a daemon restart, and never holds
  `transient` ones or those a rule keeps out.

`--timeout 0` checks what is on screen now without blocking. To follow
every arrival, close and action instead of one match, use
[`msg subscribe`](../scootnotify/cli.md#ask-the-running-daemon).

## Machine-readable docs

Every page ships as plain Markdown: the three bundles
(`/llms.txt` index, `/llms-full.txt` everything, `/llms-small.txt`
every page without its pictures and link addresses) plus one twin per
page at a stable `/<slug>.md` URL. Per-app sets (one per sidebar section) live under `/_llms-txt/`: the
`scoot msg / IPC` set is the grammar reference in one file. Commands are
in fenced blocks, and nothing meaningful is only in an image.

`--help` prints every request and action (`scoot msg --help`,
`help <verb>`), and `--help --json` gives the machine-readable form; see
the [CLI contract](../reference/cli.md) and [Actions](../msg/actions.md).
