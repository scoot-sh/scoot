---
title: Launcher
description: "The Super+d launcher, its options, and moving over from fuzzel."
url: /desktop/launcher/
sidebar_label: "Launcher"
order: 6
---

Press `Super+d`, type a few letters, press Enter, and the app opens.
The profile binds two keys to one menu, [scootlaunch](../scootlaunch/index.md):

```nix title="configuration.nix and home.nix"
programs.scoot.desktop = {
  enable = true;
  # The menu on Super+d lists XDG apps, most-launched first;
  # Ctrl+Alt+Space lists PATH executables on their own panel:
  # launcher.enable = false;  # no menu at all on this box
};
```

`Super+d` lists every XDG app (from `~/.local/share/applications` and
`XDG_DATA_DIRS`), most-launched first. `Ctrl+Alt+Space` lists `PATH`
executables. The menu draws above fullscreen windows and takes every
key while open; pressing the bind again closes it. Nothing runs while
it is closed. The ranking is kept in
`$XDG_STATE_HOME/scootlaunch/history`. A `Terminal=true` entry opens in
your terminal. The binds never fire while the session is locked.

Type a sum (`12 * 7.5`, `20% of 80`) or a conversion (`10 km in miles`)
and Enter copies the answer: see [Sums and
units](../scootlaunch/panel.md#sums-and-units).

Typing also finds open windows by title, and `Lock`, `Log out`, `Suspend`,
`Restart` and `Shut down`; all but `Lock` ask for a second Enter. See
[Windows and session
commands](../scootlaunch/panel.md#windows-and-session-commands).

From two letters on it also finds [files](../scootlaunch/panel.md#files) in
your home folder by name, and Enter opens them.

The menu follows the look. A value in your own `launch.toml` (font,
width, rows) wins per key, and `theme.targets.launcher.enable = false`
keeps the look out of the menu.

![The launcher over the session: the app list in paper and ink](/images/launcher-music-desk.png)

![The launcher over the session: the app list in navy and amber](/images/launcher-moonrise.png)

The pickers (clipboard, WiFi, Bluetooth, the screencast chooser) use
the same menu as a dmenu: lines on stdin, the selection on stdout.
`--no-run-if-empty` stays quiet on empty input and `--only-match`
refuses entries not in the list. Two differences from fuzzel's dmenu
matter to your own scripts:

- Dismissing the menu exits 1; fuzzel exits 2. Treat any nonzero exit
  as a dismiss.
- `--list-executables-in-path` lists executables on their own;
  fuzzel lists them beside the apps.

Changes apply on rebuild/switch, or with `scoot msg reload`:

| Option | Type | Default | Meaning |
|---|---|---|---|
| `desktop.launcher.enable` | bool | `true` with the profile | install the menu and bind `Super+d` and `Ctrl+Alt+Space` |
| `desktop.launcher.daemon` | enum (`"scootlaunch"`, `"fuzzel"`) | `"scootlaunch"` | which menu (see [Migrating from fuzzel](#migrating-from-fuzzel)) |
| `desktop.launcher.package` | package or null | scootlaunch (null off Linux) | your own scootlaunch build; null with the switch on fails evaluation |
| `desktop.theme.targets.launcher.enable` | bool | `true` | theme the menu from the look; `false` keeps the menu's own style |
| `desktop.keys.binds.launcher.enable` / `.launcherRun.enable` | bool | `true` | bind the app / executable menu (`false` leaves that key unbound) |

## Migrating from fuzzel

One line brings fuzzel back:

```nix title="configuration.nix and home.nix"
programs.scoot.desktop.launcher.daemon = "fuzzel";
```

With fuzzel, the menu reads `fuzzel.ini` (scootlaunch reads `font`,
`width_em` and `rows` from `programs.scootlaunch.settings` instead),
the look's colors go in as command-line flags, the ranking comes from
`$XDG_CACHE_HOME/fuzzel`, a dismiss exits 2, and the executable menu
lists apps too. The binds, the `scoot-launcher` wrapper and the
pickers stay the same.

## Troubleshooting

- *`Super+d` (or `Ctrl+Alt+Space`) opens nothing.* The binds need
  `launcher.enable` and the keymap (both on with the profile). Run
  `scoot-launcher` from a terminal; `scootlaunch --check` reports a bad
  `launch.toml`.
- *The menu lists no apps.* No `.desktop` files were found under the
  `applications` directory of `XDG_DATA_HOME` and `XDG_DATA_DIRS`.
  Both are set inside the session (`echo $XDG_DATA_DIRS`); over ssh
  they may be empty.
- *The wrong app keeps winning.* The most-launched app sorts first.
  Reset the ranking with the menu closed:
  `rm ~/.local/state/scootlaunch/history`.
- *My `launch.toml` font is ignored.* A bad file is refused
  (`scootlaunch --check` names the key). With no `font` set, the look's
  font is used, then the first well-known font found; run `scoot look
  apply` again, install DejaVu, or set `font` to a file you have.
- *Two menus stack.* Another launcher is running beside this one: turn
  this one off (`launcher.enable = false`) or uninstall the other.
