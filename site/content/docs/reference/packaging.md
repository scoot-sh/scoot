---
title: Package scoot
description: "The .deb, .rpm and Arch packages of scoot: build them, what they depend on, the login screen's scripts, licenses."
url: /reference/packaging/
sidebar_label: "Package scoot offline"
order: 9
---

scoot and its apps are written in [Blood](https://github.com/anomalyco/blood),
whose compiler no distribution has, so the packages are made with Nix, on
Linux, for your distribution's own package manager. They are in no package
repository yet.

## Build the packages

One command makes the `.deb`, the `.rpm` (Fedora's and openSUSE's) and the
`.pkg.tar.zst` of every program. `amd64` or `arm64` at the end says for
which machine, and either builds both:

```sh
nix build github:scoot-sh/scoot#legacyPackages.x86_64-linux.scoot-blood-distro.amd64
```

They are in `result/`: `scoot`, `scootbar`, `scootbg`, `scootlaunch`,
`scootlock`, `scootnotify`, `scootgreet`, `scoot-look` and
`scoot-globalshortcuts-portal`. They upgrade the packages of older versions in
place.

## What the programs need

They are linked against Debian 12's C library (glibc 2.36), so one package
fits every system at or past that. The packages name everything else that a
program links or opens by name; the build ends if one is missing.

| Program | Needs |
|---|---|
| `scoot` | `libxkbcommon`, and for a screen of its own `libinput`, `libseat` and `libudev` |
| `scootbar`, `scootlaunch`, `scootnotify`, `scootgreet` | `libxkbcommon` |
| `scootlock` | `libxkbcommon` and PAM |
| `scootbg`, `scoot-look`, `scoot-globalshortcuts-portal` | nothing past the C library |

`libEGL`, `libGLESv2` and `libgbm` are loaded when present: without them
scoot starts and draws with the CPU (see
[Backends](../scoot/backends.md#which-renderer-draws-the-frames)). X11 apps
need the `Xwayland` binary on `PATH`. A font is a suggestion, never a
dependency: without one, scootnotify still serves the bus but draws no cards,
and a look's missing fonts fall back with a note.

## The login screen's scripts

`scootgreet` runs programs it does not link: greetd (whose `agreety` is its
text login) and cage, so its package depends on both. Its two scripts,
`scootgreet-greeter` and `scootgreet-fallback`, are templates in
`resources/scootgreet`. If you package it yourself, fill them in with
`packaging/scootgreet/fill-scripts`, which takes your distribution's
`agreety` path, greetd's greeter user and the vt your greetd config uses,
and also writes the `tmpfiles.d` entry for `/var/lib/scootgreet` and a
greetd config example. `packaging/scootgreet/check-installed` checks a
built package holds all four, the scripts at mode `0755`, and
`packaging/scootgreet/check-system` checks the installed package against
the system's greetd.

## Licenses

scoot is MIT. Each package brings `LICENSE`, `NOTICE` and
`THIRD-PARTY-LICENSES`, which lists what is compiled into the programs with
its license. Only permissive ones are allowed.

## Symptoms

- *The package manager refuses the glibc version.* The system's C library is
  older than 2.36; there is no build for it.
- *`Xwayland must be on PATH` at run time.* Install XWayland beside
  scoot, or leave X11 apps off.
