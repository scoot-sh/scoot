---
title: Build your desktop
description: "Turn a bare compositor into a desktop: bar, wallpaper, launcher, notifications, lock and a login screen — one switch on NixOS, one config file anywhere else."
url: /start/compose/
sidebar_label: "Build your desktop"
order: 5
---

scoot on its own is a compositor: windows, keys, nothing else. Bring
the rest.

There are two routes. **NixOS** takes one switch. **Any other Linux**
takes one config file and a few packages.

## What a desktop needs

| Piece | What you use today | scoot's own |
|---|---|---|
| Compositor | `scoot` | ✓ live |
| Status bar | `scootbar`, or any layer-shell bar (Waybar, …) | ✓ live |
| Wallpaper | `scootbg`, started by scoot from `[wallpaper]` | ✓ live |
| App launcher | scootlaunch (`install.sh --launch`), or fuzzel | ✓ live |
| Notifications | scootnotify (`install.sh --notify`), or mako | ✓ live |
| Idle and lock | scootlock (scoot's `[lock] command`), or swaylock; swayidle | ✓ live |
| Login screen | scootgreet on NixOS; your current login screen elsewhere | [scootgreet's login screen](../../scootgreet/screen/) |
| Clipboard history | cliphist and wl-clipboard | — |
| Screenshots and screen sharing | grim, slurp and xdg-desktop-portal-wlr | — |

When a scoot-made piece ships, it replaces the tool in the same slot.
Keys and options keep their names.

## NixOS: one switch

{{< steps >}}

1. Do the NixOS steps on [Install](../install/#use-it-every-day) first:
   a `flake.nix`, your `configuration.nix` and a `home.nix`.

2. Pick a look, the same one on both sides (the system side themes the
   login screen).

   ```nix title="configuration.nix and home.nix"
   programs.scoot.desktop.look = "afterglow";
   ```

3. Rebuild.

   ```sh
   sudo nixos-rebuild switch --flake .#myhost
   ```

4. Log out. Pick **scoot** on your login screen.

{{< /steps >}}

You get every row of the table above, themed to the look. The login
screen is the one exception (see below). The looks are `afterglow` (the
default) and `linen`. You can [see them here](../../scoot/theming/).

To replace your login screen with scootgreet, add one more line. Do this
only after the desktop works:

```nix title="configuration.nix"
programs.scoot.greeter.enable = true;
```

Turn off a piece you do not want, on both sides (the system stops
installing it, your user stops running it):

```nix title="configuration.nix and home.nix"
programs.scoot.desktop.notifications.enable = false;
```

Every piece and every option: [The scoot desktop](../../desktop/).

## Any other Linux: the parts

{{< steps >}}

1. Install scoot with the [Any Linux script](../install/#use-it-every-day)
   (add `--system` to get it on your login screen, `--launch` for the
   launcher below, `--notify` for notifications). It runs the bar as a
   service for you.

2. Install the parts.

   {{< tabs sync="distro" >}}
   {{< details summary="Debian / Ubuntu" >}}

   ```sh
   sudo apt install foot fuzzel mako-notifier swaylock swayidle fonts-dejavu-core
   ```

   {{< /details >}}
   {{< details summary="Fedora / openSUSE" >}}

   ```sh
   sudo dnf install foot fuzzel mako swaylock swayidle dejavu-sans-fonts
   ```

   On openSUSE, use `zypper install` in place of `dnf install`, and
   `dejavu-fonts` in place of `dejavu-sans-fonts`.

   {{< /details >}}
   {{< details summary="Arch" >}}

   ```sh
   sudo pacman -S --needed foot fuzzel mako swaylock swayidle ttf-dejavu
   ```

   {{< /details >}}
   {{< details summary="Other Linux (Nix)" >}}

   ```sh
   nix profile add nixpkgs#foot nixpkgs#fuzzel nixpkgs#mako nixpkgs#dejavu_fonts
   ```

   Install `swaylock` and `swayidle` from your distro, not from Nix. The distro package installs the PAM file that lets your password unlock the screen.

   {{< /details >}}
   {{< /tabs >}}
3. Make the config directory.

   ```sh
   mkdir -p ~/.config/scoot
   ```

4. Write the bar config to `~/.config/scoot/bar.toml`.

   ```toml title="bar.toml"
   left = ["workspaces"]
   center = ["clock"]
   right = ["window-title"]
   ```

5. Check the bar config. The command prints `ok`.

   ```sh
   scootbar daemon --check
   ```

6. Write the scoot config to `~/.config/scoot/config.toml`. Change the image path to a picture you have.

   ```toml title="config.toml"
   [autostart]
   commands = [
       "spawn mako",
   ]

   [wallpaper]
   image = "~/Pictures/wallpaper.jpg"
   mode = "fill"

   [binds]
   "super+d" = "spawn scootlaunch"
   "super+escape" = "spawn swaylock -f"
   ```

   Without `--launch` (no `scootlaunch` on `PATH`), bind fuzzel
   instead: `"super+d" = "spawn fuzzel"`. A bind is one command, so
   there is no fallback: a missing binary logs a warning and the
   key does nothing.

7. Log out and pick **scoot** on your login screen. Installed without
   `--system`? Press `Ctrl+Alt+F3`, log in, and run:

   ```sh
   scoot-session
   ```

{{< /steps >}}

The bar is at the top and the wallpaper behind your windows.
`Super+d` opens the launcher. `Super+Escape` locks the screen.

Already running scoot? Do steps 2 to 6, then apply the change without
a restart:

```sh
scoot msg reload
```

A reload starts the new `[autostart]` entries once.

> **Symptom:** the bar does not show.
> Run `journalctl --user -u scootbar` and read the error. "no font" means step 2 did not install DejaVu. Install it, then run `systemctl --user restart scootbar`.

> **Symptom:** the wallpaper does not show.
> scoot needs `scootbg` on your `PATH`. Run `command -v scootbg`. No output means `scootbg` is not installed. Install it, then run `scoot msg reload`.

> **Symptom:** `Super+d` does nothing.
> Run `scootlaunch` in a scoot terminal. An error there names the cause. If it opens, read the scoot log for a warning about `[binds]`. Bound fuzzel instead? Run `fuzzel` the same way.

### Lock the screen when you leave

`Super+Escape` locks with scootlock. To lock after a quiet spell, set
`idle_timeout` in `[lock]`; switching the screens off takes a small
swayidle script. Both are in [Lock](../../scoot/configure/#lock).

### Pick a look

Each look is a set of files: `config.toml` colors, a `bar.toml`, a
wallpaper and terminal colors. The install script writes the first
three with `--look afterglow` (or any look's name), never over a
file you already have. The terminal and app colors are in the look's
folder; each look's README lists them.

{{< link-card title="The two looks" description="afterglow (dark, the default) and linen (light)" href="../../scoot/theming/" >}}

{{< callout type="tip" title="Bring your own" >}}

Any bar, launcher or notification daemon that speaks the standard
Wayland protocols works. Put it in `[autostart]` instead. Waybar, wofi
and dunst all work. [What works](../../scoot/protocols/).

{{< /callout >}}

## Where next

- [Keybindings](../../scoot/keybindings/): every key, and how to add your own.
- [scootbar modules](../../scootbar/modules/): sound, network, battery, tray, your own buttons.
- [scootbg](../../scootbg/): a wallpaper per output or per workspace, or from a link.
- [Troubleshooting](../../troubleshooting/): find a fix by symptom.
