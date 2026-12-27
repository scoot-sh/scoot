---
title: Releases
description: "Get a scoot release, know which file is which, and verify it: checksums, provenance, SBOM."
---

Every release is one tag, `vX.Y.Z` (`v0.2.1`), holding every binary at
that version: the compositor with `scoot msg`, the wallpaper daemon,
the bar, the launcher, the notification daemon and the shortcuts portal.
Which versions work together is in [Versions and
compatibility](./versions.md).

Releases up to v0.9.0 hold the programs written in Rust, later ones those
written in [Blood](https://github.com/anomalyco/blood). Settings, commands,
key bindings and file names are the same; [what differs](./nix.md#blood-or-rust)
is little. A release's notes say which it holds.

## Which file to download

A release holds one set of files per architecture (`x86_64-linux`,
`aarch64-linux`), plus the sources everything was built from:

| File | What it is |
|---|---|
| `scoot-<version>-<arch>` | The compositor (plus the `scoot msg` client, the only client) |
| `scootbg-<version>-<arch>` | The wallpaper daemon |
| `scootbar-<version>-<arch>` | The status bar |
| `scootlaunch-<version>-<arch>` | The application launcher |
| `scootnotify-<version>-<arch>` | The notification daemon |
| `scoot-globalshortcuts-portal-<version>-<arch>` | The portal through which apps register global shortcuts |
| `scoot-<version>-licenses.txt` | The licenses of what is compiled into the binaries |
| `scoot-<version>-vendored.tar.gz` | The source: the exact tagged tree, with everything needed to build the programs in Rust offline (`vendor/`, `.cargo/config.toml`, `THIRD-PARTY-LICENSES`, `OFFLINE-BUILD.txt`). The programs in Blood are in `blood/`; their compiler and libraries are not in the file |
| `sbom-scoot-<version>.cyclonedx.json` | What is compiled into the binaries, as CycloneDX JSON |
| `SHA256SUMS` | The checksum of every file above |

The binaries are the default build: GPU rendering on real hardware, CPU
elsewhere, and X11 apps when `Xwayland` is on `PATH` (see [Builds and
renderers](./builds.md)). They are linked against Debian 12's C library
(glibc 2.36), so they run on any glibc distro at or past that. Any 64-bit x86
or ARM processor will do: no AVX, and nothing past ARMv8.0.

The easy way to get them: the [install
script](../../start/install/#use-it-every-day) picks the right files
for your machine, checks them against `SHA256SUMS`, and installs the
session files beside them.

## Tagged releases only

The [install script](../../start/install/#use-it-every-day) installs
tagged releases only: the newest, or the one `--version` names. To run
`main`, use the Nix flake, whose rolling release is numbered
`0.3.<commits on main>` so it sorts above every 0.2.x tag (see
[Install](../start/install.md)).

## Run them on your distro

The wallpaper daemon and the portal need nothing but a C library. The
bar, the launcher and the notification daemon need `libxkbcommon`. The
compositor needs that and, to run on a screen of its own, three more:

| Distro | Install (compositor only) |
|---|---|
| Debian 12 / Ubuntu 24.04 and newer | `apt install libseat1 libinput10 libxkbcommon0 libudev1` |
| Fedora 43 and newer | `dnf install libseat libinput libxkbcommon systemd-libs` |
| Arch | `pacman -S seatd libinput libxkbcommon systemd-libs` |

Older distributions work if they provide the same sonames
(`libinput.so.10`, `libseat.so.1`, `libudev.so.1`,
`libxkbcommon.so.0`). Up to v0.9.0 the compositor also needs pixman
(`libpixman-1-0`, elsewhere `pixman`). musl distros (Alpine) are not
covered. Check what you have:

```sh
chmod +x scoot-0.2.1-x86_64-linux   # release downloads carry no executable bit
./scoot-0.2.1-x86_64-linux --version
```

It prints one line and exits; a missing `libxkbcommon` is named. The
other three are looked for when `scoot --tty` starts, so `--version`
does not miss them; the install script does.

## Verify a download

> **Symptom:** you want to know the file you fetched is the file the
> release built.
>
> Check the checksum first (it catches a corrupt or swapped download),
> then the provenance (it ties the file to the public build that made
> it).

```sh
sha256sum -c SHA256SUMS
```

Every line must report `OK`. Then the provenance: each file carries a
keyless GitHub attestation, checked with the `gh` CLI:

```sh
gh attestation verify scoot-0.2.1-x86_64-linux --owner scoot-sh --signer-workflow scoot-sh/scoot/.github/workflows/release.yml
```

Keep `--signer-workflow`: `--owner` alone accepts an attestation from
any workflow in the organization. A verified file prints who built it
and from which commit. The SBOM is plain JSON:

```sh
jq '.components | length' sbom-scoot-0.2.1.cyclonedx.json
jq -r '.components[].name' sbom-scoot-0.2.1.cyclonedx.json | sort | head
```

## Where releases come from

A tag on `main` starts the [release
workflow](https://github.com/scoot-sh/scoot/blob/main/.github/workflows/release.yml),
which builds every file above in public and publishes the GitHub
Release with that version's changelog as its notes. Maintainers: [Cut a
release](./cut-a-release.md).
