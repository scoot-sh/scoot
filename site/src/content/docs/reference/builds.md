---
title: Builds and renderers
description: "The one scoot package, how the renderer is chosen, and the CPU-only minimal build."
---

There is one build: `scoot`. On real hardware it renders on the GPU,
and in a VM or container on the CPU; the default (`auto`) picks per
session. This page covers that choice, X11 apps, and the CPU-only
minimal build.

## Which build do I need?

Just `scoot`, from the binary cache
([Use the binary cache](../start/binary-cache.md)). It loads the GPU
libraries at run time, so the same binary starts with or without a GPU
stack installed.

For X11 apps you **turn them on**; you don't pick another package.
Turn them on only if you run X11 apps: Xwayland adds about 344 MiB,
and any X client can read other X clients' keystrokes by design. Install
the `Xwayland` binary beside scoot (the Nix package already has it on
`PATH`) and set `--xwayland` or `[xwayland] enabled`. More in
[XWayland](../scoot/xwayland.md).

The Nix package's process is named `.scoot-wrapped`, so `pgrep -x
scoot` finds nothing; use `pgrep -x .scoot-wrapped`.

### Do I have a GPU?

`auto` behaves differently with and without a GPU. Check with:

```sh
ls /dev/dri/renderD*
```

- **No output** → no GPU. `auto` uses the CPU renderer, which is fully
  supported.
- **A render node (for example `renderD128`)** → a GPU exists. On real
  hardware, `auto` uses the GPU renderer under `--tty`. In a VM the
  node is usually software (llvmpipe), several times *slower* than the
  CPU renderer, so `auto` stays on the CPU; `--renderer gpu`
  overrides it.

### Say it in the config

The package option is `programs.scoot.package` (home-manager and NixOS
alike). Leave it at the default:

```nix title="configuration.nix"
programs.scoot = {
  enable = true;
  session.enable = true;
};
```

The same package name works with `nix profile add` and `nix run`.

## Which renderer draws the frames

`--renderer cpu|gpu|auto` (config: `[renderer] backend`, env:
`SCOOT_RENDERER`) picks what composites each frame. The default is
`auto`: the GPU renderer on real hardware under `--tty`, the CPU
renderer in VMs, containers, nested and headless sessions. An
explicit `--renderer cpu` or `--renderer gpu` always wins over `auto`.

Every session logs one `renderer chosen` line:
`requested=… source=… tier=… reason=…`. When the tier is not what you
expected, read `reason=` first. Full rules and symptoms:
[Backends and rendering](../scoot/backends.md#which-renderer-draws-the-frames).

`--renderer gpu` on a box with no GPU stack warns under `--tty`, naming what
is missing, and keeps the CPU renderer; elsewhere it refuses to start. `auto`
there picks the CPU renderer; it never fails startup. On real hardware the GPU renderer
uses about a quarter of the CPU time.

## The smallest build: CPU only

The scoot in [Blood](./nix.md#blood-or-rust) has no smaller build, and needs none:
it starts and draws with no `libEGL`, no `libGLESv2` and no `libgbm` installed, in a
container as on a screen of its own.

The scoot in Rust can be built smaller.
`cargo build --release -p scoot --no-default-features` builds the CPU
renderer alone, with no GPU or X11 code, no libgbm, and no C compiler
needed. There `--renderer gpu` warns and keeps the CPU renderer, and
`auto` picks cpu with reason `no-scanout-tier`. There is no Nix package
for it.

The default features are the GPU tier and `xwayland`. System libraries
per feature, the toolchain floor and the offline build: [Package scoot
offline](./packaging.md).
