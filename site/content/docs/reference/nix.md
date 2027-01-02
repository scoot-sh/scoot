---
title: Nix flake reference
description: "Every flake output scoot ships: packages, apps, modules, the overlay, and the macOS split."
url: /reference/nix/
sidebar_label: "Nix flake reference"
order: 5
---

The install pages show the commands. This page lists what they refer
to.

## Outputs

Packages (`packages.<system>.*` on `x86_64-linux`):

| Name | Gives you | Pick it when |
|---|---|---|
| `scoot` | the compositor plus the `scoot msg` client (`$out/bin` carries only `scoot`); GPU and CPU renderers in one binary, picked at run time, with Xwayland on `PATH` (Linux only) | the default everywhere; VM, container, nested-only, real hardware, X11 apps too |
| `scoot-look` | the look format tool: validates a look and renders a catalog entry at build time (no compositor in its closure, Linux and macOS alike) | `programs.scoot.lookPackage` without the flake's wrappers, or a plain build-time render |
| `scootbg` | the wallpaper daemon (Linux only) | `[wallpaper]` without the desktop profile |
| `scootbar` | the status bar, no font in its closure (Linux only) | the bar with your own fonts |
| `scootbar-demo` | the bar with a bundled font as its default | trying the bar on a box with no fonts |
| `scootlaunch`, `scootnotify`, `scootlock`, `scootgreet`, `scoot-globalshortcuts-portal` | the launcher, the notification daemon, the lock screen, the login screen and the shortcuts portal (Linux only) | one of them by itself |
| `default` | `scoot`; client-only on macOS | `nix run` without choosing |
| `scoot-blood`, `scootbar-blood` and so on | the same packages under the names they had in 0.10 | an older config that names them |

Apps (`nix run` mirrors three of them: `default`, `scootbar` and
`scootbar-demo`; there is no `scootbg` or docs-site app):

```sh
nix run github:scoot-sh/scoot -- --nested -- foot
nix run github:scoot-sh/scoot -- msg windows
nix run github:scoot-sh/scoot#scootbar-demo -- daemon --right clock
```

Modules: `nixosModules` and `homeModules` both ship `default`,
`scoot` and `scootbar`. The desktop profile's NixOS half is
`nixosModules.scoot` (`programs.scoot`, including `desktop`); its
user half is `homeModules.scoot` plus `homeModules.scootbar` for the
bar.

## Blood instead of Rust

scoot and its apps are written in [Blood](https://github.com/anomalyco/blood).
Up to 0.10 the flake had them in Rust too, with the same settings, commands
and key bindings. Those are gone: `programs.scoot.blood.enable = false` is now
an error. Take the line out, or keep it and pin the flake to `v0.10.0`, and please
[say why](https://github.com/scoot-sh/scoot/issues). Every module and feature
is built in, so the `features` lists do nothing and warn, and `.override` on
a package fails with that reason. To patch the source, use `overrideAttrs` with
`patches`, `prePatch`, `postPatch` or `src`; paths are as in the
repository's `src/`. Other hooks do not reach the compiler.

A config that names a package itself, such as
`inputs.scoot.packages.${system}.scoot` or the overlay's `pkgs.scoot`, had the
one in Rust up to 0.10. The same name now gives the one in Blood, and nothing
warns.

What the ones in Rust did otherwise:

- **A bad config file** no longer keeps the bar or the launcher away. They
  start with their built-in settings and say what is wrong; the Rust ones
  refused to start.
- **A second scoot on a control socket in use** is refused. The Rust one took
  the socket away from the first.
- **`launch.toml` must be a file.** A pipe, also as `--config <(…)`, is refused.
- **A list where `config.toml` has a table**, such as `scroll = [60]`, is noted
  in the log and ignored. The Rust one could fill in the settings by their order.
- **Input methods** such as fcitx5 don't reach a lock screen's password field,
  whichever locker you use. Layouts, dead keys and Compose work there.
- **On a layout of another script**, such as Russian or Greek, the built-in key
  bindings work. With the Rust one they did nothing there.
- **The bar keeps** the text of a push module and the state of its bell through
  a full reload.

## The overlay

`overlays.default` adds `pkgs.scoot` and `pkgs.scoot-look` and, on
Linux, `pkgs.scootbg` and `pkgs.scootbar`:

```nix title="configuration.nix"
nixpkgs.overlays = [ inputs.scoot.overlays.default ];
```

They are the flake's own builds, not rebuilt against your nixpkgs, so
they come from the binary cache. On macOS it adds only `scoot-look` and
the client-only `scoot`. It never adds `scootbar-demo`.

On every platform it also adds `pkgs.scoot-look-evergreen`, an
[add-on look](../scoot/theming.md#add-on-looks). That one is built from
your own package set, not the flake's, and it is unfree, so nixpkgs
refuses it unless you allow it. Nothing uses it until you add it to
`programs.scoot.looks`.

Keep the flake's inputs following your nixpkgs, or the modules build
against a second nixpkgs:

```nix title="flake.nix"
home-manager.inputs.nixpkgs.follows = "nixpkgs";
```

Without the `follows`, the first rebuild compiles a duplicate
dependency tree.

## Keep settings in your dotfiles

Settings you change while scoot runs, in the
[settings window](../scoot/settings-window.md) or with `scoot msg set`, work
with no Nix setup. To keep them in your dotfiles, name the file once:

```nix title="home.nix"
programs.scoot.settingsFile = "~/dotfiles/scoot/settings.toml";
```

Switch, then run `scoot msg reload`. scoot makes the file, with what you had
already changed in it. From then on it writes there directly: a change needs no
rebuild, and you commit the file when you like. Write the path in quotes;
without them Nix would copy the file to its read-only store, and the build stops
and says so.

A key in `programs.scoot.settings` wins over that file, so leave out what you
want to change while scoot runs.

## macOS: client only

On macOS, `scoot` is client-only: `scoot msg` drives a compositor
running on Linux. It needs
macOS 15 on Apple silicon, and so does `scoot-look`. For macOS 14 the last
client is in the flake at `v0.10.0`, with `programs.scoot.blood.enable = false`. The home-manager module manages the config file on
any system, so a config edited on a Mac can deploy to a Linux box.
`scoot-look` builds on macOS too. `scootbg` and `scootbar` are
Linux-only; on macOS a `[wallpaper]` section is written as is and
installs nothing.

## Symptoms

> **Symptom:** rebuild fails with `not of type 'TOML value'` naming
> `programs.scoot.settings`.
> A value in `settings` has no TOML form (a Nix function, say).
> A value of the wrong scoot type (a string for `layout.gap`) still
> builds, and scoot refuses it at session start — see [Failure
> semantics](../scoot/configure.md#failure-semantics).
