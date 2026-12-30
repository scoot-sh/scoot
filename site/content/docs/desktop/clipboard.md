---
title: Clipboard
description: "A clipboard history that survives the app that copied, with a picker."
url: /desktop/clipboard/
sidebar_label: "Clipboard"
order: 5
---

Copy in one window, close it, and the paste still works: every copy
lands in a cliphist history, restorable with one keypress. The profile
turns it on.

```nix title="configuration.nix and home.nix"
programs.scoot.desktop = {
  enable = true;
  # A longer tail in a moved db:
  # clipboard.maxItems = 250;
  # clipboard.dbPath = "/home/you/.cache/cliphist-test/db";
  # No history at all on this box:
  # clipboard.enable = false;
};
```

Two watcher units (the clipboard and the primary selection) feed one
history and run only in a scoot session; `wl-copy` and `wl-paste` are
on `PATH`. The history keeps 100 entries by default, oldest dropped
first, each at most 5 MB, byte for byte (trailing newlines and images
survive). Press `Super+v`: the picker shows the newest first, each
entry's history number, then its text. Enter puts the picked entry back
on the clipboard, then paste as usual.

![The clipboard history picker over the session: four entries, each a history number then its text, newest first and highlighted, in the afterglow look](/images/clipboard-picker.png)

The history survives the app closing; the live selection does not. So
`Ctrl+v` right after closing the source finds nothing: open the
picker, press Enter, paste.

Copies from password managers that set the `x-kde-passwordManagerHint`
type are never stored (`wl-copy --sensitive` sets it). Managers that
do not set it are stored, so treat the history as sensitive.

The history is wiped as the session locks, and nothing copied while
locked is recorded. Without the idle policy there is no lock event, so
wipe it yourself with `cliphist wipe`. The db lives at
`~/.cache/cliphist/db` (honoring `XDG_CACHE_HOME`) unless `dbPath`
moves it. It survives reboots, is not encrypted, and any process
running as you can read it.

Changes apply on rebuild/switch, without logging out:

| Option | Type | Default | Meaning |
|---|---|---|---|
| `desktop.clipboard.enable` | bool | `true` with the profile | keep history, put `wl-copy`/`wl-paste` on `PATH`, bind the picker |
| `desktop.clipboard.maxItems` | int (at least 1) | `100` | history entries kept, oldest dropped first |
| `desktop.clipboard.dbPath` | string or null | `null` (cliphist's default) | history db path: absolute, letters, digits and `._/+@-` only |
| `desktop.theme.targets.clipboard.enable` | bool | `true` | theme the picker from the look; `false` keeps the menu's own style |

## Troubleshooting

- *Close the app and the paste is empty.* Open the picker (`Super+v`),
  Enter on the entry, paste. If the picker is empty too, check
  `systemctl --user status scoot-clipboard-store` (and
  `scoot-clipboard-primary-store`), then `cliphist list`.
- *`Super+v` opens nothing.* The bind needs `clipboard.enable` and the
  keymap (both on with the profile). With an empty history the picker
  exits at once without showing.
- *Escape clears my clipboard.* A cancelled pick changes nothing. If the
  selection changed anyway, another clipboard manager is running; only
  one should.
- *A password is in the history.* The app did not set the hint: delete
  the entry (`cliphist list | scootlaunch --dmenu | cliphist delete`)
  or `cliphist wipe`.
- *Copies made while locked are in the history.* Check
  `scoot-clipboard-store`; entries from before the lock were still
  wiped.
- *Two pickers or two histories.* Another manager runs beside this one.
  Turn this one off or uninstall the other.
