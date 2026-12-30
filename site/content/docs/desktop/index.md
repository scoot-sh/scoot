---
title: The scoot desktop
description: "One switch plus a look for the full lightweight desktop — bar, wallpaper, lock, notifications, hardware keys."
url: /desktop/
sidebar_label: "Desktop profile"
order: 1
section_title: "The scoot desktop"
section_order: 2
section_hint: "Everything, set up together"
---
Turn on the profile, pick a look, rebuild, log out, and choose
**scoot** on your login screen. On NixOS that is two short additions,
one per side:

```nix title="configuration.nix"
programs.scoot = {
  enable = true;
  desktop.enable = true;
  look = "afterglow";  # the login screen and system fonts follow it
};
```

```nix title="home.nix"
programs.scoot = {
  enable = true;
  desktop.enable = true;
  look = "afterglow";  # or linen
};
```

Set the same look on both sides: your side themes the desktop, the
system side themes the login screen and picks the system fonts.

**You get** the bar, the wallpaper, idle and lock, notifications, a
launcher (`Super+d`), clipboard history, screenshots and screen
sharing, volume and brightness keys with an on-screen display, night
light, a polkit agent and keyring, and GTK and Qt themed to the look.
Power policy, the input method and the scootgreet login screen stay
opt-in.

![The full scoot desktop in afterglow, the default look: the bar with an unread count, two terminals, the launcher open and three notification cards over the afterglow wallpaper](/images/full-look.png)

**Your other sessions and your login screen stay.** To undo, set
`desktop.enable = false;` on both sides and rebuild, or boot the
previous generation.

**Starting from nothing?** The three files (`flake.nix`,
`configuration.nix`, `home.nix`) are on
[Install](../start/install.md#use-it-every-day), ready to copy.

**Which file does a snippet go in?** Each snippet is titled with its
file. The system side (`configuration.nix`) installs services and
system packages; your side (`home.nix`) writes the config and runs
your user services. Most pieces need both halves.

## Set up the flake

The [Install](../start/install.md#use-it-every-day) page has the whole
`flake.nix`. The flake is also on FlakeHub as `scoot-sh/scoot`:

```nix title="flake.nix"
{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    scoot.url = "https://flakehub.com/f/scoot-sh/scoot/*.tar.gz";
  };
}
```

or `fh add scoot-sh/scoot`. `*` follows every merge to `main`, whose
versions sort one minor ahead of the last release. A constraint like
`0.3.*` stops following `main` once 0.3.0 is released; pin a full
version from the flake's page to hold still. Either way, set up the
[binary cache](../start/binary-cache.md) or Nix compiles everything
locally.

Leave `scoot.inputs.nixpkgs.follows = "nixpkgs"` **off**: the cache
holds binaries built against scoot's own pinned nixpkgs, so following
yours makes the first build compile locally. Package names, the
overlay, `nix run` and the macOS split are in the [Nix flake
reference](../reference/nix.md).

## NixOS

The profile turns on the login-screen session entry, which adds scoot
beside your existing sessions without changing the default. Without
the profile, set `session.enable` yourself. The greeter replaces your
login screen, so it stays opt-in and is refused beside GDM or SDDM.
Logging in starts the session described in [First
session](../start/first-session.md).

### What a switch does

A switch never ends your session. The running compositor keeps its
old build until the next login. User units whose files changed (the
bar, the notification daemon, the clipboard watchers) restart and
reattach to the running compositor. When the compositor exits, the
session's units stop with it; log back in for the new build.
`systemctl --user restart scoot.service` therefore ends the session.

> **Symptom:** after a switch the bar logs "cannot connect to the
> Wayland compositor" over and over while the session targets stay
> active.
>
> The session outlived its compositor. `systemctl --user status
> scoot.service` shows the state and `journalctl --user -u
> scoot.service` the exit. Stop the leftovers (`systemctl --user stop
> scoot.service scoot-session.target`) and log in again.

Which side owns what:

| Side | Owns |
|---|---|
| NixOS (`programs.scoot` in `configuration.nix`) | system packages (scoot, scootbg, the idle and lock tools, the portals, the OSD, night light, the polkit agent and keyring); the login-screen session entry; the locker's PAM service and the greetd keyring unlock; the docked-lid rule; PipeWire; system dconf; the power policy (with `power.enable`); the greeter |
| Home Manager (`programs.scoot` in `home.nix`) | the themed config files; the portal and chooser config; the screenshot tools; the secrets client; the user units (idle, notifications, clipboard, night light, bar feed, OSD, polkit agent) and `scoot-session.target`; the volume and brightness scripts behind the keys; the power-profile switch and charge button |

## Home Manager

Standalone home-manager (Nix on another distro, or a `home.nix`
deployed from another machine) takes the same `home.nix`. Its flake is
on [Install](../start/install.md#use-it-every-day), under **Nix on
another Linux**.

A home-manager-only setup still needs two things from the system: a
locker your distribution installs, because the profile's Nix-built
locker cannot check passwords outside NixOS (see [Home-manager on
another distro](./idle-lock.md#home-manager-on-another-distro)), and
backlight rights, or dimming does nothing.

## Which sessions start the units

Every profile unit (idle, notifications and the bar feed, the
clipboard watchers, the profile's bar) starts in
`scoot-session.target` and stops when the scoot session ends. Logging
in to GNOME, KDE, niri or Hyprland with the same home config leaves
them stopped. A bar set up without the profile stays a
`graphical-session.target` unit.

If you start scoot without `scoot-session` (a hand-written greetd
entry or `startwm.sh` running `scoot --tty`), start the target once
the display is known, and stop it on the way out:

```sh
systemctl --user import-environment WAYLAND_DISPLAY XDG_CURRENT_DESKTOP XDG_SESSION_TYPE
systemctl --user start scoot-session.target
# ... on exit:
systemctl --user stop scoot-session.target
```

Home Manager installs the target, so this works without the NixOS
session entry. A `sessionScript` entry (`scoot --tty -- session.sh`)
gets none of this; use `[autostart]` for startup programs.

## Without flakes

`nix run github:scoot-sh/scoot -- --nested -- foot` tries it with
nothing installed, and `nix profile add` keeps it (see
[Install](../start/install.md)). Without Nix, build from source and
bring your own bar, launcher and session script; everything the
profile automates is documented on this site.

The profile never sets `programs.scoot.package`, so [pick a
build](../start/install.md#which-build-do-i-need) there and the whole
desktop follows it.

`desktop.enable` without `programs.scoot.enable`, and a `look` without
`desktop.enable`, fail evaluation naming the missing switch; an
unknown `look` fails naming the catalog.

## The pieces

Each piece of the profile has its own page.

## Pick a look

Choose the look, what the app theme covers, and a wallpaper from a link. See [Look and theme](./look.md).

## App theme

Moved to [Look and theme](./look.md#app-theme).

## Wallpaper from a link

Moved to [Look and theme](./look.md#wallpaper-from-a-link).

## Idle and lock

The dim, lock and screen-off schedule, the locker and its PAM setup. See [Idle and lock](./idle-lock.md).

## Notifications

scootnotify as the notification daemon, and moving over from mako. See [Notifications](./notifications.md).

<a id="migrating-from-mako"></a>

## Clipboard

A history that outlives the app that copied, with a picker. See [Clipboard](./clipboard.md).

## Launcher

The `Super+d` launcher, and moving over from fuzzel. See [Launcher](./launcher.md).

<a id="migrating-from-fuzzel"></a>

## Screenshots and screen sharing

Screen sharing through the portals, and screenshots. See [Screenshots and screen sharing](./screenshots.md).

## Sound, brightness keys and the on-screen display

PipeWire, the volume and brightness keys, and the on-screen display. See [Sound, brightness keys and the on-screen display](./sound.md).

## Night light

Warm the screen after dark. See [Night light](./night-light.md).

## Privilege prompts and the keyring

The polkit agent and the keyring. See [Privilege prompts and the keyring](./auth.md).

## Terminal, files, and removable media

The terminal, file opening, user directories and automounting. See [Terminal, files, and removable media](./apps.md).

## WiFi and Bluetooth

The WiFi and Bluetooth pickers. See [WiFi and Bluetooth](./network.md).

## Hardware keys and desktop actions

The keymap for hardware keys and desktop actions. See [Hardware keys and desktop actions](./keys.md).

## Power

Power profiles, lid and low-battery policy, and a charge limit (opt-in). See [Power](./power.md).

<a id="profiles"></a>

<a id="lid-power-key-low-battery"></a>

<a id="charge-limit"></a>

## Displays

Scale and power that follow the connected monitors. See [Displays](./displays.md).

## The greeter

The greeter, and a TTY autologin without one. See [The login screen](./login.md).

## Without a greeter (TTY autologin)

Moved to [The login screen](./login.md#without-a-greeter-tty-autologin).

## Input method

fcitx5 for CJK and compose input (opt-in). See [Input method](./input-method.md).

<a id="trying-it-headless"></a>

## XWayland, and what comes next

**XWayland** is a runtime knob: `desktop.xwayland.enable` turns on the
compositor's `[xwayland] enabled`, and the default `scoot` package
already carries XWayland (see [the install
page](../start/install.md#which-build-do-i-need)).

Every piece has one boolean, plus a package override where a package
is involved. `false` means the daemon is not started; changes apply on
rebuild/switch.

| Slot | Type | Default | What it turns on |
|---|---|---|---|
| `desktop.launcher.enable` (+ `daemon`) | bool (+ enum, package) | `true` | [Launcher](./launcher.md): scootlaunch on `Super+d` and `Ctrl+Alt+Space` |
| `desktop.capture.enable` | bool + packages | `true` | [Screenshots and screen sharing](./screenshots.md): portal backends, PipeWire, grim and slurp, the output chooser |
| `desktop.auth.enable` / `desktop.secrets.enable` | bool + packages | `true` | [Privilege prompts and the keyring](./auth.md): the polkit agent, and gnome-keyring unlocked once per login |
| `desktop.audio.enable` | bool + package | `true` | [Sound, brightness keys and the on-screen display](./sound.md): PipeWire with WirePlumber, the volume/brightness toast (and the wob fallback) and its key binds |
| `desktop.clipboard.enable` (+ `maxItems`, `dbPath`, three packages) | bool (+ int, path, packages) | `true` | [Clipboard](./clipboard.md): history kept, picker bound, wiped at lock |
| `desktop.nightlight.enable` | bool + package | `true` | [Night light](./night-light.md): wlsunset on a schedule, gammastep for location mode |
| `desktop.power.enable` | bool + package | `false` | [Power](./power.md): profiles on `Super+p`, lid and low-battery suspend, charge limit |
| `desktop.theme.enable` | bool + package | `false` | GTK and Qt theme, dark mode ([Look and theme](./look.md#app-theme)) |
| `desktop.apps.terminal.enable` / `desktop.apps.fileManager.enable` | bool + package | terminal `true`, file manager `false` | [Terminal, files, and removable media](./apps.md): foot, `xdg-open` and the user dirs; pcmanfm |
| `desktop.apps.network.enable` / `desktop.apps.bluetooth.enable` | bool + packages | `true` | [WiFi and Bluetooth](./network.md): pickers on `Super+w` / `Super+b` and the bar's modules |
| `desktop.displays.enable` (+ `profiles`) | bool (+ list) | `true` | [Displays](./displays.md): scale and power set live per connected set of monitors, never writing the config |
| `desktop.inputMethod.enable` (+ `daemon`, `addons`, package) | bool (+ enum, list, package) | `false` | [Input method](./input-method.md): fcitx5 with a themed candidate window |
| `desktop.automount.enable` | bool + package | `true` | [Terminal, files, and removable media](./apps.md): udiskie automount, internal disks ignored |
