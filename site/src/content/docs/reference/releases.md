---
title: Releases
description: "Get a scoot release, know which file is which, and verify it: checksums, provenance, SBOM."
---

Every release is one tag, `vX.Y.Z` (`v0.2.1`), holding every binary at
that version: the compositor with `scoot msg`, the wallpaper daemon,
the bar, the launcher and the notification daemon. Which versions work
together is in [Versions and compatibility](./versions.md).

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
| `scoot-<version>-vendored.tar.gz` | The exact tagged tree plus `vendor/` (every dependency), `.cargo/config.toml`, `THIRD-PARTY-LICENSES` and `OFFLINE-BUILD.txt` |
| `sbom-scoot-<version>.cyclonedx.json` | The locked dependencies of every shipped binary (their union), CycloneDX 1.3 |
| `SHA256SUMS` | The checksum of every file above |

The binaries are the default build: GPU rendering on real hardware, CPU
elsewhere, and X11 apps when `Xwayland` is on `PATH` (see [Builds and
renderers](./builds.md)). They are built on Debian 12 (glibc 2.36), so
they run on any glibc distro at or past that. For a CPU-only build,
build from the vendored tarball ([Package scoot
offline](./packaging.md)).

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

The bar, the wallpaper daemon and the notification daemon need nothing
but a C library. The launcher needs `libxkbcommon`. The compositor
needs five system libraries, taken from `ldd`:

| Distro | Install (compositor only) |
|---|---|
| Debian 12 / Ubuntu 24.04 and newer | `apt install libseat1 libinput10 libxkbcommon0 libudev1 libpixman-1-0` |
| Fedora 43 and newer | `dnf install libseat libinput libxkbcommon systemd-libs pixman` |
| Arch | `pacman -S seatd libinput libxkbcommon systemd-libs pixman` |

Older releases work if they provide the same sonames
(`libinput.so.10`, `libseat.so.1`, `libudev.so.1`,
`libpixman-1.so.0`, `libxkbcommon.so.0`). musl distros (Alpine) are not
covered. Check what you have:

```sh
chmod +x scoot-0.2.1-x86_64-linux   # release downloads carry no executable bit
./scoot-0.2.1-x86_64-linux --version
```

It prints one line and exits; a missing library is named.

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
