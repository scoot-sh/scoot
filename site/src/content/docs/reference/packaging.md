---
title: Package scoot offline
description: "Build scoot from vendored sources with no network: toolchain, system libraries per feature, forks, licenses."
---

Build the scoot written in Rust the way a distro builder does: from a
source tree that needs no network, with a toolchain and system libraries
you provide. The Arch, deb and rpm recipes live under
[`packaging/`](https://github.com/scoot-sh/scoot/blob/main/packaging/arch/README.md)
and build this way; no distro packages are published yet.

## Packages of the programs in Blood

Releases after v0.9.0 hold the programs written in
[Blood](https://github.com/anomalyco/blood), whose compiler no
distribution has. On Linux with Nix, one command makes their `.deb`,
`.rpm` (Fedora's and openSUSE's) and `.pkg.tar.zst` packages; `amd64` or
`arm64` at the end says for which machine, and either builds both:

```sh
nix build github:scoot-sh/scoot#legacyPackages.x86_64-linux.scoot-blood-distro.amd64
```

They are in `result/`. They have the names of the packages this page
builds and upgrade those in place, with your package manager. There is one
more, `scootlock`, the lock screen. Everything below is about Rust.

## Get the sources

Releases ship a vendored tarball: the exact tagged tree plus `vendor/`
(every dependency, crates.io and git alike), `.cargo/config.toml`
(pointing cargo at `vendor/`), `THIRD-PARTY-LICENSES` (every crate and
its license) and `OFFLINE-BUILD.txt` (these build steps). One command
makes the same tarball from any clean checkout:

```sh
scripts/vendor-release.sh --out ./dist --check-offline
```

It stages `git archive HEAD` (the commit, never the working tree), and
`--check-offline` builds it with no network first, so any network
access fails the run.

Unpack and build from the `source/` directory:

```sh
cargo build --workspace --locked --offline
```

`--locked` is required: the committed `Cargo.lock` is what was tested.
The two git dependencies (the Smithay and `wayland-backend` forks)
resolve from `vendor/` through this part of the tarball's
`.cargo/config.toml`:

```toml title=".cargo/config.toml"
[source.crates-io]
replace-with = "vendored-sources"

[source."git+https://github.com/scoot-sh/smithay?rev=b65cbc5f6b1279e4f03aab950d7ee2a817f4ddfb"]
git = "https://github.com/scoot-sh/smithay"
rev = "b65cbc5f6b1279e4f03aab950d7ee2a817f4ddfb"
replace-with = "vendored-sources"

[source."git+https://github.com/scoot-sh/wayland-rs?rev=2e85192e25423423fe515f9c9066819883d8fe74"]
git = "https://github.com/scoot-sh/wayland-rs"
rev = "2e85192e25423423fe515f9c9066819883d8fe74"
replace-with = "vendored-sources"

[source.vendored-sources]
directory = "vendor"
```

## What you need

A Rust toolchain at or past the floor below, and these system
libraries. Depend on the sonames.

| Feature set | Links (sonames) | Release `scoot` |
|---|---|---|
| default (GPU tier and `xwayland`) | libinput.so.10, libseat.so.1, libudev.so.1, libpixman-1.so.0, libxkbcommon.so.0, plus glibc and libgcc_s; `xwayland` adds no library but needs the `Xwayland` binary on `PATH` at run time | 8.3 MB |
| `--no-default-features` (CPU-only) | the same | 6.7 MB |

The default build links no GPU library, so it runs on a box with none:
`libEGL`, `libGLESv2` and `libgbm` are loaded at run time when present.
On Debian 13 the sonames resolve to `libinput10`, `libseat1`,
`libudev1`, `libpixman-1-0` and `libxkbcommon0`, with `libgbm1` and
`libdrm2` as `Suggests`, never `Depends`. Without the GPU tier,
`--tty` presents through DRM dumb buffers (see
[Backends](../scoot/backends.md#which-renderer-draws-the-frames)).

The small build is for Rust from source, on machines that never have a GPU:
less to compile, no C compiler and a smaller file. The scoot in Blood is one
program for all of them; it needs no GPU library to start.

`scootlaunch` also links `libxkbcommon.so.0` (`libxkbcommon0` on
Debian, Ubuntu and openSUSE; `libxkbcommon` on Fedora and Arch), plus
`libm.so.6` from the C library. The loader needs it even for the
headless commands (`--list`, `--query`, `--run-id`).

`scootgreet` links the same keyboard library and `libm.so.6`. It also
runs programs it does not link: greetd (whose `agreety` is its text
login) and cage, so a package depends on both by name, and recommends
scoot, the session its text login starts. Its two scripts,
`scootgreet-greeter` and `scootgreet-fallback`, are templates in
`crates/scootgreet/scripts`: fill them in with
`packaging/scootgreet/fill-scripts`, which takes your distribution's
`agreety` path, greetd's greeter user and the vt your greetd config uses,
and also writes the `tmpfiles.d` entry for `/var/lib/scootgreet` and a
greetd config example. `packaging/scootgreet/check-installed` checks a
built package holds all four, the scripts at mode `0755`, and
`packaging/scootgreet/check-system` checks the installed package against
the system's greetd.

`scootbar`, `scootbg`, `scootnotify` and
`scoot-globalshortcuts-portal` link nothing past the C library. A font
is a suggestion, never a dependency: without one, scootnotify still
serves the bus but draws no cards, and a look's missing fonts fall back
with a note. DejaVu is a good suggestion; Debian 12 packages none of
the Nerd families the shipped looks name.

### Toolchain floor: Rust 1.88

The workspace sets `rust-version = "1.88"`. Distro toolchains at the
time of writing (check again when you package):

| Distro | rustc | Builds from the distro toolchain? |
|---|---|---|
| Debian 13 trixie | 1.85.1 | No — use rustup or trixie-backports/sid |
| Debian 12 bookworm | 1.63 | No |
| Debian sid | 1.96.1 | Yes |
| Ubuntu 24.04 noble | 1.75 | No |
| Ubuntu 25.10 questing | 1.85.1 | No |
| Ubuntu 26.04 resolute | 1.93.1 | Yes |
| Fedora 43 | 1.99.0 | Yes |
| Arch | 1.99.0 | Yes |
| Alpine edge | 1.99.0 | Yes |
| openSUSE Tumbleweed | 1.98.1 | Yes |
| Nix / NixOS | the flake's pinned toolchain | Yes (never the distro's) |

## Forks: what is pinned and why

Two dependencies are scoot-sh forks, pinned by exact rev (details in
[dev/forks.md](https://github.com/scoot-sh/scoot/blob/main/dev/forks.md)):

| Fork | Pinned rev | Why it exists |
|---|---|---|
| [scoot-sh/smithay](https://github.com/scoot-sh/smithay/tree/scoot/cursor-dmabuf-storage) (`scoot/cursor-dmabuf-storage`, on upstream `0ff00983`) | `b65cbc5f` | fixes for explicit sync, XWayland selection and drag, pixman scaling, buffer scale, XSETTINGS, dma-buf scanout, shutdown on a lost seat, and a keymap that only the first client could read |
| [scoot-sh/wayland-rs](https://github.com/scoot-sh/wayland-rs/tree/scoot/bounded-dispatch) (`scoot/bounded-dispatch`, on the 0.3.17 release) | `2e85192e` | caps the file descriptors one client can queue, so an idle client cannot exhaust the compositor's, and bounds each dispatch, so one client writing without pause cannot stop the compositor serving the others; applied through `[patch.crates-io]` |

## Licenses and advisories

scoot is MIT. `THIRD-PARTY-LICENSES` lists every third-party crate in
the tarball with its license. Only permissive licenses are allowed
(MIT, Apache-2.0, ISC, BSD-3-Clause, Unicode-3.0, Zlib, Unlicense,
0BSD; see `deny.toml`). RustSec advisories are checked continuously;
the two accepted ones are recorded in `deny.toml` with reasons (an
archived proc-macro with no runtime exposure, and an unmaintained font
parser that reads only local fonts).

## Symptoms

- *The offline build tries the network.* `.cargo/config.toml` is
  missing: build from the unpacked tarball or a `vendor-release.sh`
  staging tree, not a bare `git clone`. With the config and
  `--offline`, cargo names the crate it could not find instead of
  fetching.
- *`error: the lock file needs updating`.* The build ran without
  `--locked`, or the tree changed after staging. Re-stage from a clean
  checkout and keep `--locked`.
- *`rustc 1.XX is not supported`.* The toolchain is older than 1.88:
  use rustup or a distro release that qualifies.
- *`Xwayland must be on PATH` at run time.* Install XWayland beside
  scoot, or leave X11 apps off.
