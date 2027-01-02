---
title: scootlaunch CLI reference
description: "Every scootlaunch command and flag that ships today: the panel, --list, --query, --run-id, --dmenu, --run, --windows, --emoji, --switcher, --looks, --looks-msg, --copy, --all, --lenient, --json, --check, and the agent JSON schema."
url: /scootlaunch/cli/
sidebar_label: "CLI reference"
order: 4
---

Every `scootlaunch` command and flag. What scootlaunch is for is in
[Overview](./index.md). The panel's keys, config and theming are in
[The panel](./panel.md).

## Commands

```sh
scootlaunch                                # open the panel (see The panel)
scootlaunch --font PATH                    # the panel with an explicit typeface
scootlaunch --config PATH                  # the panel with an explicit config file
scootlaunch --check [--config PATH]        # validate the config file and exit
scootlaunch --list                         # every visible entry: id and name per line
scootlaunch --list --all                   # hidden entries too, with their reason
scootlaunch --list --json                  # the agent JSON schema, one array
scootlaunch --list --all --json            # hidden entries included, with hidden set
scootlaunch --list --lenient               # Exec quoting the way GLib reads it
scootlaunch --query TEXT                   # entries ranked for TEXT, best first
scootlaunch --query TEXT --json            # the agent JSON schema, in ranked order
scootlaunch --query ""                     # empty query: by frecency, then name
scootlaunch --run-id ID [--action A]       # launch one entry headlessly, one JSON object
scootlaunch --dmenu [flags]                # lines on stdin, the pick on stdout
scootlaunch --run                          # the panel over executables on $PATH
scootlaunch --windows                      # the panel over open windows; Enter activates
scootlaunch --emoji                        # the panel over the emoji; Enter copies
scootlaunch --switcher                     # scoot's Alt+Tab switcher UI (scoot starts it)
scootlaunch --looks                        # the look and wallpaper picker
scootlaunch --looks-msg REQUEST            # one request to the open picker, JSON reply
scootlaunch --copy TEXT                    # put TEXT on the clipboard and stay to answer pastes
scootlaunch --help                         # print help
scootlaunch --version                      # print the version
```

`--all` and `--json` need `--list` or `--query` (`--lenient`
also shapes the panel's index and `--run-id`). `--action` needs
`--run-id`. `--font` is a panel option; `--config` belongs to the
panel and `--check`. `--list`, `--query`, `--run-id`, `--check`,
`--dmenu`, `--run`, `--windows`, `--emoji`, `--switcher`, `--looks`,
`--looks-msg` and `--copy` cannot combine. `--looks` takes `--font` and `--config`;
`--looks-msg` takes neither. `--check` refuses a bad config
file with exit 1, except a bad value in `[effects]`: that prints on
stderr and exits 0, as the panel ignores it. TEXT is the next
argument after `--query`, whatever it holds. Anything else is a loud
error: exit 2, naming the flag and the supported list, never silently
ignored. The panel launches the picked entry (exit 0) or nothing on
dismiss (exit 1): a launch prints nothing.

## Copy

`scootlaunch --copy TEXT` puts TEXT, at most 4 KiB, on the clipboard. It
prints `copied` once the text is there, then stays to answer pastes and
exits 0 when something else is copied or the compositor goes. It exits 1
and says why when it cannot copy. The panel runs it for an
[answer](./panel.md#sums-and-units) and an [emoji](./panel.md#emoji).

## Dmenu mode

`--dmenu` reads lines on stdin and prints the pick on stdout, with
fuzzel's meaning for each flag below. A dmenu pick prints and launches
nothing. The panel takes the look's shadow, fill and opening ([Depth and
motion](./panel.md#depth-and-motion)), and exits the moment it prints.

```sh
printf 'wifi-a\nwifi-b\n' | scootlaunch --dmenu --prompt='wifi: ' --no-run-if-empty --only-match
```

Stdin is read to EOF before the first frame (after 5 s, what arrived is
shown). At most 1 MiB and 65,536 lines, each at most 4 KiB (longer lines
are cut). Non-UTF-8 input is decoded lossily. There is no icon protocol:
`foo\0icon\x1fbar` is one literal line. A tab shows as spaces up to the
next 8-column stop, as in fuzzel, so `cliphist list`'s `id<TAB>text`
reads as two columns; the pick still prints the line as it arrived, tab
included. An empty query shows stdin order.

| Flag | Type / default | Example |
|---|---|---|
| `--prompt TEXT` | text, `"> "` | `--prompt='wifi: '` |
| `--prompt-only TEXT` | text, none (needs `--dmenu`) | `--prompt-only='key for net: '` |
| `--password` | flag, `*` | `--password` |
| `--no-run-if-empty` | flag, off | `--no-run-if-empty` |
| `--only-match` | flag, off | `--only-match` |
| `--index` | flag, off | `--index` |
| `--placeholder TEXT` | text, empty | `--placeholder='pick one'` |
| `--layer overlay` | `top` or `overlay`, `overlay` | `--layer=overlay` |

`--prompt` text takes its value attached (`--prompt=TEXT`) or as the
next argument. `--prompt-only` is an input field with no list: stdin
is not read at all (a password or WiFi-key prompt reading from
`/dev/null`). `--password` masks the entry with `*` and hides the list; the secret is
written to stdout only on Enter, never logged or left in a core dump.
Paste is refused, and Ctrl+Left, Ctrl+Right and Ctrl+W act on the whole
entry, so nothing shows where the spaces are. `--no-run-if-empty` exits 1 without
opening on empty stdin. With `--prompt-only` stdin is never read, so
`--prompt-only --no-run-if-empty` always exits 1 without opening.
`--only-match` makes Enter with no match do
nothing (without it the typed text prints); Ctrl+Enter still prints
the typed text, even with `--only-match`. `--index` prints the
0-based stdin position of the pick instead of its line. The panel is
always the `overlay` layer; `top` is accepted and draws the same.

Exit codes: 0 for a printed pick, 1 for a dismiss (Escape), an empty
feed with `--no-run-if-empty`, or a runtime failure, 2 for a usage
error (an unsupported flag, a missing value, `--dmenu` combined with
another command). A second `scootlaunch --dmenu` while one is open
opens a second panel: dmenu instances neither listen for nor send the
single-instance toggle.

## Run mode

`--run` (alias `--list-executables-in-path`, fuzzel's flag) opens the
panel over every executable file on `$PATH` (the first directory naming
a basename wins, at most 65,536 names). Typing filters, frecency orders,
and Enter launches the pick by basename, as an apps pick launches.
Ctrl+Enter runs the typed text split on spaces. Nothing prints;
dismissing exits 1.

Run mode shares the panel's single-instance toggle with the bare
panel. A second `scootlaunch --run` (or bare `scootlaunch`) while one
is open dismisses the first, which exits 1, and itself exits 0 without
opening or launching anything.

```sh
scootlaunch --run
scootlaunch --list-executables-in-path
```

## Windows mode

`--windows` opens the panel over the compositor's open windows through
`wlr-foreign-toplevel-management`. Enter (or a click) activates the
chosen window and exits 0; Escape exits 1. It takes the panel's flags
(`--font`, `--config`, `--lenient` for the icon index, the
[per-invocation colors](#per-invocation-colors) and `--layer`) and no
dmenu flag. A compositor without the protocol is a refusal naming it
(exit 1) before any panel opens. Rows, icons, the bind to use and the
failure cases are in [The panel](./panel.md#windows).

Windows mode shares the panel's single-instance toggle: a second
`scootlaunch --windows` (or a bare `scootlaunch` or `--run`) while one
is open dismisses the first, which exits 1, and itself exits 0 without
opening. `--dmenu` neither listens nor signals.

```sh
scootlaunch --windows
```

## Switcher mode

`--switcher` draws scoot's window switcher (<kbd>Alt</kbd>+<kbd>Tab</kbd>; see
[Windows](../scoot/windows.md#window-switcher)). You do not need to run it:
scoot starts it on the first <kbd>Alt</kbd>+<kbd>Tab</kbd> (its `[switcher]
command`), and it stays running after that, idle until the next switch. It
follows scoot's `switcher` event and draws a strip of cards on the output
the switch started on, in the launcher's look (font, font weight, colors, radius,
shadow, icon theme and app colors). The pictures of the windows come from the
compositor by [`ext-image-copy-capture-v1`](../scoot/protocols.md#screen-capture-ext-image-copy-capture-v1);
they are asked for only while the strip is open, and only for the cards in
sight. It takes no keyboard: scoot handles the
keys. A click on a card switches to that window.

Unlike the panel, the switcher reads the look and its font once, when it
starts. A look change (a new look, an edit to `launch.toml`, or a font,
weight or color in the config) shows after it restarts: run
`pkill -f 'scootlaunch --switcher'`, and scoot starts it again at the next
<kbd>Alt</kbd>+<kbd>Tab</kbd>.

It takes `--font`, `--config` and `--lenient` like the panel. One runs per
Wayland display: a second exits 0 at once. It exits 0 when scoot goes away,
and 1 when it cannot start (no scoot socket, no Wayland display, no
layer-shell). If it is missing or crashes, the switcher still works from the
keyboard.

```sh
scootlaunch --switcher
```

## Per-invocation colors

Seven `rrggbbaa` flags override the look's roles for one open, above
your file and the look. `--layer=overlay` is accepted the same way.

| Flag | Role |
|---|---|
| `--background-color` | panel fill (its alpha becomes the panel's opacity) |
| `--text-color` | input and row text |
| `--border-color` | panel border |
| `--selection-color` | selected row fill |
| `--selection-text-color` | selected row text |
| `--match-color` | matched characters (on the selected row too when it contrasts with the fill; else the inverted chip, so the row stays legible) |
| `--prompt-color` | prompt text |

Only `--background-color` may be translucent; any other color with an
alpha past `ff` is refused loudly (exit 2), since the panel draws
those roles solid.

## Ranking

The query matches case-insensitively (Unicode folded, so `strasse`
finds `Straße`) against the name, generic name, keywords and Exec
basename, in that weight order. A prefix beats a scattered match.
Each launch adds frecency weight: recent and frequent entries rank
higher, but never above a much better text match. The history lives
at `$XDG_STATE_HOME/scootlaunch/history` (default
`~/.local/state`); deleting it clears the bonus. An entry's desktop
actions rank as their own rows ("Firefox: New Private Window") but
print once, at the best row's position. Dmenu mode keeps no history:
an empty query shows stdin order.

## The agent JSON schema

`--list --json` prints one JSON array. Each entry carries `id`,
`name`, `generic_name`, `comment`, `keywords`, `icon` (name or path),
`exec` (the expanded argv), `terminal`, `dbus_activatable`, `actions`
(`[{id, name}]`), `path` (the desktop file) and `hidden` (null, or the
reason: `NoDisplay`, `OnlyShowIn`, `NotShowIn`, `TryExec`). Absent
optionals serialize away rather than as nulls. `--query TEXT --json`
prints the same schema in ranked order.

```sh
scootlaunch --list --json | jq '.[] | select(.id == "org.mozilla.firefox.desktop")'
scootlaunch --query "fire" --json | jq '.[0] | {id, name}'
```

## Run one entry headlessly

`--run-id ID [--action A]` launches one entry with no compositor
connection and no surface, exactly as a panel pick launches it ([What a
pick launches](./panel.md#what-a-pick-launches)), but with no activation
token, so an already running single-instance app may not come forward.

Stdout carries exactly one JSON object, nothing else. Exit 0 prints a
success object; exit 1 prints an error object. Notes and warnings go
to stderr.

| Field | Type / default | Example |
|---|---|---|
| `ok` | `true` on success | `true` |
| `pid` | number, when a child was spawned | `4242` |
| `scope` | text, when the scope move landed | `"app-scootlaunch-firefox.desktop-1a2b3c4d.scope"` |
| `activated` | `true`, when the launch was an in-place activation | `true` |
| `detached` | `true`, when the launch went through the bus-less fallback | `true` |

Only the fields that happened are present. A spawn whose scope move
was refused still runs: `pid` is set, `scope` is absent, and one
warning names the refusal on stderr.

```sh
scootlaunch --run-id org.mozilla.firefox.desktop
# {"ok":true,"pid":4242,"scope":"app-scootlaunch-org.mozilla.firefox.desktop-1a2b3c4d.scope"}
scootlaunch --run-id org.mozilla.firefox.desktop --action new-private-window
# {"ok":true,"pid":4310,"scope":"app-scootlaunch-org.mozilla.firefox.desktop-9f8e7d6c.scope"}
```

The id matches exactly (`firefox.desktop`); the `.desktop` suffix may
be left off when it names exactly one entry (`firefox`). Anything
else never launches: a prefix, a fuzzy match, or a suffix-insensitive
form naming more than one entry is an error. Hidden entries (`--all`)
are still launchable by id. The action must name one of the entry's
`actions` exactly.

| `code` | Meaning |
|---|---|
| `invalid-id` | empty, longer than 1024 bytes, or holding control characters |
| `unknown-id` | no entry matches |
| `ambiguous-id` | the suffix-insensitive form matches more than one entry |
| `invalid-action` | empty, longer than 1024 bytes, or holding control characters |
| `unknown-action` | the entry has no action with that id |
| `launch-failed` | the spawn or activation failed (nothing started) |

Exit codes: 0 for a launch, 1 for a refused launch (the error object
above), 2 for a usage error (`--action` without `--run-id`,
`--run-id` combined with another command, a missing value).

> **Symptom:** `--run-id` says `unknown-id` for an app the list shows.

The list shows the exact id: copy it whole, suffix included. A typed
prefix never launches.

> **Symptom:** `--run-id` says `launch-failed` with no window.

The `Exec` target vanished between the index and the launch, or the
activation was refused and no `Exec` fallback exists. The object's
`error` names the step; the index note on stderr names the file.

## Look picker

`--looks` opens the look and wallpaper picker and `--looks-msg REQUEST`
drives the open one. Both are covered on [The look picker](./looks.md):
the keys, what a preview writes, and every request and reply.

## Troubleshooting

> **Symptom:** an app is missing from the list.

Ask for the hidden entries with their reasons:

```sh
scootlaunch --list --all --json | jq '.[] | select(.hidden != null) | {id, hidden}'
```

A `TryExec` reason means its helper is not installed or not
executable. An entry dropped entirely (not even listed with
`--all`) has no usable `Exec` — an unknown `%x` field code is the
usual cause — and the run says so on stderr with the file and the
reason. `--lenient` recovers the entries whose quoting breaks the
spec's rule but parses the way GLib reads them.

> **Symptom:** the list is stale after editing a desktop file.

Any change to a desktop file, the locale or `$XDG_CURRENT_DESKTOP`
rescans on the next run; there is nothing to clear.

> **Symptom:** a dmenu script that worked under fuzzel fails loudly.

`scootlaunch --dmenu` speaks the flags in the table above and
`--index` / `--placeholder` only. Any other fuzzel flag exits 2
naming the flag, so a script with another flag fails instead of
silently changing meaning.
