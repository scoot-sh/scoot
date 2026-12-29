---
title: Nix flake reference
description: "Every flake output scoot ships: packages, apps, modules, the overlay, and the macOS split."
---

The install pages show the commands. This page lists what they refer
to.

## Outputs

Packages (`packages.<system>.*` on `x86_64-linux`):

| Name | Gives you | Pick it when |
|---|---|---|
| `scoot` | the compositor plus the `scoot msg` client (`$out/bin` carries only `scoot`); GPU and CPU renderers in one binary, picked at run time, with the `xwayland` feature compiled in and Xwayland on `PATH` (Linux only) | the default everywhere; VM, container, nested-only, real hardware, X11 apps too |
| `scoot-look` | the look format tool: validates a look and renders a catalog entry at build time (no compositor in its closure, Linux and macOS alike) | `programs.scoot.lookPackage` without the flake's wrappers, or a plain build-time render |
| `scootbg` | the wallpaper daemon (Linux only) | `[wallpaper]` without the desktop profile |
| `scootbar` | the status bar, no font in its closure (Linux only) | the bar with your own fonts |
| `scootbar-demo` | the bar with a bundled font as its default | trying the bar on a box with no fonts |
| `default` | `scoot-blood`, what the modules install; client-only on macOS | `nix run` without choosing |
| `scoot-blood`, `scootbar-blood` and so on | each program as written in [Blood](https://github.com/anomalyco/blood) (on macOS only `scoot-blood`, client-only) | one of them by itself |

The CPU-only [minimal build](./builds.md#the-smallest-build-cpu-only)
has no Nix package.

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

## Blood or Rust

scoot and its apps exist twice, in [Blood](https://github.com/anomalyco/blood)
and in Rust, with the same settings, commands and key bindings. On Linux the
modules and `nix run` take the ones in Blood. To go back to Rust:

```nix title="configuration.nix and home.nix"
programs.scoot.blood.enable = false;
```

NixOS and home-manager each have the switch, so set both. A `package` you set
yourself is kept. The programs in Blood have every module and feature built
in, so the `features` lists count only for the Rust ones. The packages named `scoot`, `scootbar` and so on, the
overlay's too, are the Rust ones. The [downloads](./releases.md) are the ones
in Blood in every release after v0.9.0.

What differs with the ones in Blood:

- **A bad config file** no longer keeps the bar or the launcher away. They
  start with their built-in settings and say what is wrong; the Rust ones
  refuse to start.
- **A second scoot on a control socket in use** is refused. The Rust one takes
  the socket away from the first.
- **`launch.toml` must be a file.** A pipe, also as `--config <(…)`, is refused.
- **A list where `config.toml` has a table**, such as `scroll = [60]`, is noted
  in the log and ignored. The Rust one may fill in the settings by their order.
- **Input methods** such as fcitx5 don't reach a lock screen's password field,
  whichever locker you use. Layouts, dead keys and Compose work there.
- **On a layout of another script**, such as Russian or Greek, the built-in key
  bindings work. With the Rust one they do nothing there.
- **The bar keeps** the text of a push module and the state of its bell through
  a full reload.

## The overlay

`overlays.default` adds `pkgs.scoot` and `pkgs.scoot-look` and, on
Linux, `pkgs.scootbg` and `pkgs.scootbar`:

```nix title="configuration.nix"
nixpkgs.overlays = [ inputs.scoot.overlays.default ];
```

They are the flake's own builds, not rebuilt against your nixpkgs, so
they come from the binary cache. The modules install the programs in
Blood with or without it. On macOS it adds only `scoot-look` and the client-only `scoot` and `scoot-blood`. It never adds `scootbar-demo`.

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

## macOS: client only

On macOS, `scoot` is client-only: `scoot msg` drives a compositor
running on Linux. The default package is `scoot-blood`, which needs
macOS 15 on Apple silicon. On macOS 14, use the Rust build: the package
`scoot`, or `programs.scoot.blood.enable = false` in the module. The home-manager module manages the config file on
any system, so a config edited on a Mac can deploy to a Linux box.
`scoot-look` builds on macOS too. `scootbg` and `scootbar` are
Linux-only; on macOS a `[wallpaper]` section is written as is and
installs nothing.

## Symptoms

> **Symptom:** a build stops with `bwrap: setting up uid map: Permission
> denied` or `lets no ordinary program make a user namespace`.
> Take scoot from [the binary cache](../start/binary-cache.md), without
> `inputs.nixpkgs.follows` on the scoot input: then nothing is built. To build
> it after all on Ubuntu 24.04 or later, turn Nix's `sandbox` on, and up to
> scoot 0.10 also run
> `sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0`.

> **Symptom:** rebuild fails with `not of type 'TOML value'` naming
> `programs.scoot.settings`.
> A value in `settings` has no TOML form (a Nix function, say).
> A value of the wrong scoot type (a string for `layout.gap`) still
> builds, and scoot refuses it at session start — see [Failure
> semantics](../scoot/configure.md#failure-semantics).
