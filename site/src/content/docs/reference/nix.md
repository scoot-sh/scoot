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
| `default` | `scoot` on every system (client-only on macOS) | `nix run` without choosing |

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

## Blood instead of Rust (experimental)

On Linux, `programs.scoot.blood.enable = true;` takes scoot and its apps as
written in [Blood](https://github.com/anomalyco/blood) instead of the Rust
ones. It is off by default, not everything is there yet, and it has had
little use on real hardware: keep a second way into the machine. NixOS and
home-manager each have the switch, so set both. A `package` you set yourself
is kept.

## The overlay

`overlays.default` adds `pkgs.scoot` and `pkgs.scoot-look` and, on
Linux, `pkgs.scootbg` and `pkgs.scootbar`:

```nix title="configuration.nix"
nixpkgs.overlays = [ inputs.scoot.overlays.default ];
```

They are the flake's own builds, not rebuilt against your nixpkgs, so
they come from the binary cache. With the overlay applied, the modules'
`package` and `wallpaper.package` default to them. On macOS it adds only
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

## macOS: client only

On macOS, `scoot` is client-only: `scoot msg` drives a compositor
running on Linux. The home-manager module manages the config file on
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
