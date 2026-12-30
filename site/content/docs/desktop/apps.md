---
title: Terminal, files, and removable media
description: "The terminal, file opening, the user directories and automounting."
url: /desktop/apps/
sidebar_label: "Terminal, files, media"
order: 11
---

`Super+Return` opens `foot`, so the profile installs foot and sets
`TERMINAL=foot`. The look themes it (the [terminal
target](./look.md#app-theme)). The profile also sets up what "open
this" goes through:

- `xdg-open` on `PATH`, and `BROWSER=xdg-open`: a link opens in your
  `x-scheme-handler/https` default. The profile ships no browser.
- The XDG user directories exist: `~/Downloads`, `~/Pictures` (where
  [screenshots](./screenshots.md) land), `~/Documents` and the rest.
- With the file manager on, directories and mounted drives open in it.

The file manager (pcmanfm) is off by default:

```nix title="configuration.nix and home.nix"
programs.scoot.desktop.apps.fileManager.enable = true;   # pcmanfm
```

Without it, `xdg-open` still opens files and links; a directory opens
in a browser's file listing if one is installed, or fails with "no
method available".

A default text editor makes `git`, `xdg-open` on a text file and
everything that reads `EDITOR` agree:

```nix title="configuration.nix and home.nix"
programs.scoot.desktop.apps.editor.default = "nvim";   # or "helix"
```

This installs the editor (Neovim follows the look's colorscheme), sets
`EDITOR` and `VISUAL`, and opens `text/*` files in it inside the
terminal. Your own `EDITOR`, `VISUAL` or text association wins.

Removable drives mount on insert, under `/run/media/$USER/`, with a
notification whose *Browse* action opens the drive. An encrypted
(LUKS) drive asks for its passphrase first. The machine's own disks
are left alone, so a dual-boot box's other partitions stay unmounted.
The automounter is udiskie, as `scoot-automount.service`; your
`~/.config/udiskie/config.yml` still applies. With home-manager's own
`services.udiskie` on, that one runs instead.

**Unmount before you unplug**, or buffered writes are lost. One
command unmounts and powers the drive off:

```sh
udiskie-umount -d /run/media/$USER/LABEL
```

Wait for it to return, then unplug. `udiskie-umount -a` unmounts every
removable drive.

Changes apply on rebuild/switch; a new `TERMINAL` or `BROWSER` reaches
apps started after the next login:

| Option | Type | Default | Meaning |
|---|---|---|---|
| `desktop.apps.terminal.enable` | bool | `true` with the profile | foot on `PATH` (home-manager's `programs.foot` package wins when on), `TERMINAL=foot` |
| `desktop.apps.terminal.package` | package or null | foot (null off Linux) | the terminal to install; `Super+Return` still runs `foot`, so rebind it for another terminal |
| `desktop.apps.fileManager.enable` | bool | `false` | the file manager on `PATH`, directories and mounts opening in it |
| `desktop.apps.fileManager.package` | package or null | pcmanfm (null off Linux) | another file manager |
| `desktop.apps.fileManager.desktopEntry` | string | `"pcmanfm.desktop"` | the `.desktop` entry directories open with (`"thunar.desktop"` beside a thunar `package`) |
| `desktop.apps.editor.default` | null, `"nvim"` or `"helix"` | `null` | the default editor: install it, set `EDITOR` and `VISUAL` (above nixpkgs' `nano`, below a plain assignment of yours), open `text/*` in it through the terminal; null does nothing |
| `desktop.apps.editor.package` | package or null | neovim or helix, following the default (null off Linux) | the editor to install (home-manager's `programs.neovim`/`programs.helix` package wins when on) |
| `desktop.automount.enable` | bool | `true` with the profile | udisks2 on the system and the udiskie unit for you (left out while home-manager's `services.udiskie` is on) |
| `desktop.automount.package` | package or null | udiskie (null off Linux) | your own udiskie build |

A null `package` beside its switch fails evaluation. `xdg-open`,
`BROWSER` and the user directories come with the terminal or the file
manager (`xdg-open` and `BROWSER` also with the automounter). Your own
`xdg.userDirs` and `xdg.mimeApps` values replace the profile's
(`xdg.userDirs.enable = false`, or your own
`xdg.mimeApps.defaultApplications."inode/directory"`).

## Troubleshooting

- *Activation stops: "Existing file '…/.config/user-dirs.dirs' would
  be clobbered"* (or `mimeapps.list`). Move your file aside, or set
  home-manager's `backupFileExtension`.
- *A browser cannot make itself the default.* With the file manager on,
  `~/.config/mimeapps.list` is read-only. Set the default in Nix:
  `xdg.mimeApps.defaultApplications."x-scheme-handler/https" = "firefox.desktop";`
  (and `x-scheme-handler/http`, `text/html`).
- *A drive does not mount.* Check `systemctl --user status
  scoot-automount`. *Skipped* means no udisks2 on the system; a
  home-manager-only setup needs `services.udisks2.enable` there.
  Running but nothing mounted: `udisksctl status` lists what udisks2
  sees, and `udisksctl mount -b /dev/sdX1` shows the refusal. *Failed*
  with `start-limit-hit` usually means a bad
  `~/.config/udiskie/config.yml` (`journalctl --user -u
  scoot-automount` says); fix it, then `systemctl --user reset-failed
  scoot-automount` and `systemctl --user start scoot-automount`.
- *An internal partition does not automount.* By design: mount it with
  `udisksctl mount -b /dev/...`, which asks for the admin password.
