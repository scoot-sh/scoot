# Packages for Debian, Ubuntu, Fedora and Arch, and x86-64

The programs in Blood as `.deb`, `.rpm` and `.pkg.tar.zst`, for arm64 and x86-64, beside the Rust
packages in `packaging/`. Measured on 2026-12-24 on vm2 (aarch64, 12 cores shared with other work),
Blood 0.0.22.

    nix build .#legacyPackages.aarch64-linux.scoot-blood-distro.arm64    # or .amd64; both build on either machine
    blood/bench/distro.sh result out debian12 fedora43 arch/amd64        # try them; Linux with user namespaces
    STORE=folder blood/bench/distro-tests.sh scootbar scoot              # the tests as x86-64 programs
    blood/bench/distro-plants.py                                         # the planted bugs
    blood/bench/processor-cost.sh DEFAULT GENERIC                        # what BLOOD_CPU=generic costs

## What is there

| | Where |
|---|---|
| Clang with the headers and libraries of Debian 12, pinned by hash, as `BLOOD_CC` | `nix/blood-portable-cc.nix` |
| One table: what each program needs and who has it, its files and scripts, the three formats | `nix/blood-distro.nix` |
| Nine packages: `scoot-blood`, `scootbar-blood`, `scootbg-blood`, `scootlaunch-blood`, `scootlock-blood`, `scootnotify-blood`, `scootgreet-blood`, `scoot-look-blood`, `scoot-globalshortcuts-portal-blood` | each conflicts with the Rust package of the same name and provides it |

**Why no container builds them.** What makes a program run on an old system is the glibc it is linked
against. So it is linked against Debian 12's own files, taken from `snapshot.debian.org`: the same as a
build on Debian 12 would use, without its image, and from either machine for both. nfpm then writes
all three formats from one build.

**The build holds the table against the programs.** It ends when a program is linked to, or opens by
name, a library that its package does not name; when a named library or program is not used; when a
program asks for more than glibc 2.36, for another loader, or names a path in `/nix`.

Units, D-Bus files, session entry and login files are those of `packaging/` and `resources/`, not copies.

## Proven

In a clean system each (rootless containers), `bench/distro.sh` installs the lock by itself, then all nine, checks every
dependency's name, every `--version`, units, examples and login files, then starts a desktop as an
ordinary user: `scoot --headless` with foot and the bar, typing by `scoot msg`, an X program, the wallpaper,
the launcher, and the lock with that system's own PAM (a wrong password refused, the right one
accepted). The bus starts notifications and the portal by their files. `--tty` gets as far as asking for
the seat. The Rust name cannot be installed beside it. Nothing is left after removal.

| System | glibc | arm64 | x86-64, under qemu |
|---|---|---|---|
| Debian 12 | 2.36 | 78 of 78 checks | 78 of 78 |
| Ubuntu 24.04 | 2.39 | 78 of 78 | not run |
| Debian 13 | 2.41 | 78 of 78 | not run |
| Fedora 43 | 2.42 | 78 of 78 | not run |
| Arch | 2.44 | no such image | 77 of 77 |

All on 928f0c9a9 with the dead keys' table added; the code after it was only built. One run of Debian 12 for x86-64 ended after 60 s with an error of podman that was not kept; two more passed. The pictures of the desktop, the launcher and the lock were looked at for all six.

**The tests as x86-64 programs**, compiled by the x86-64 Blood compiler, all of it under qemu-user in Debian 13
(`bench/distro-tests.sh`): 1771 of 1789 pass. The 18 others say nothing about our programs:

- 4 of `scoot` need `/dev/udmabuf`, which a container does not have. They fail on arm64 in a container too.
- 14 (5 in `scoot`, 5 in `scootkit`, 3 in `scootbar`, 1 in `scootlock`) meet the emulator. Each cause was shown by a
  small program: `posix_spawn` of a program that does not exist reports success, and returns before the child has
  its process group; `/proc/self/maps` opens as a memfd; `/proc/PID/stat` has 0 for the session.

**Planted bugs**: 30 of 30 caught, each once, over several states of the code (`bench/distro-plants.py`, and three in `bench/planted/distro.txt`): a dependency left out, a wrong loader,
a unit that is missing, a script that cannot start, files left behind, and so on.

**What x86-64 under qemu-user proves**: that the programs link, start, talk to each other and draw the
same there, and that the structures they hand to the kernel and to libraries fit x86-64 too. **What it does not**:
speed, graphics drivers, a seat, a login, races that only a real processor shows. No real x86-64
machine has run them.

**Old processors.** With `generic`, scoot, the bar, scootbg and scootnotify start on an emulated Cortex-A72
(Raspberry Pi 4), and scoot draws; built with Blood's default, all four end there with an illegal instruction.
On an emulated `qemu64`, which has no AVX, the eight packaged programs that were asked answer `--version`
and scoot draws.

## Measured

**What `generic` costs: nothing that could be measured.** `processor-cost.sh`, arm64, nothing else running, medians
of 7 in turns, 1920x1080. The runs of one program differ by a quarter and more, so a cost of a few percent would not show.

| | Blood's default | `generic` |
|---|---|---|
| A whole frame of the compositor | 10.9 ms | 10.9 ms |
| A picture of the screen | 16.4 ms | 15.2 ms |
| `scootbg`, a fade of 2 s | 11.6 ms | 10.4 ms |
| The compositor for the same | 77.3 ms | 74.7 ms |
| Blur: a new wallpaper under frosted cards (3 rounds) | 6.8 ms | 6.5 ms |

On x86-64 it was not measured: there the default is `x86-64-v3` (AVX2), so it may well cost something.

| | Blood | Rust |
|---|---|---|
| The first answer when the bus starts the notifications, medians of 3 rounds of 100 | 9.8, 8.6, 8.8 ms | 10.9, 8.9, 8.9 ms |
| All ten programs for one architecture, from nothing, 4 jobs | 104 s | not built here |
| The three package formats from them | 3 s | not built here |
| Nine `.deb` files for arm64 | 11.4 MB | not built here |

**The start by the bus is level, not won.** Single starts take 4 to 24 ms for both. Blood's median was lower in those three rounds
and in one of 25, Rust's in two rounds of 40 (9.2 and 10.3 ms against 9.6 and 10.7).

**Size and the compiler's level.** With Blood's usual `--opt=3` three programs were larger than Rust's. `nix/blood-apps.nix`
now has a level for each program; two of the three are smaller for it, and so is the launcher. Sizes in kB, arm64:

| | `3` | `2` | `s` | Rust | Taken |
|---|---|---|---|---|---|
| `scootbg` | 2111 | 1964, now 1972 | 1748 | 2102 | `2`: `s` reads PNGs slower |
| `scootgreet` | 2522 | 2357 | 2088, now 2106 | 2119 | `s`: a key 176 us against 177, start 10.1 ms against 10.2 |
| `scootlaunch` | 3231 | 3030 | 2689 | 3347 | `2`: as fast as `3`, and less memory in the end; linked with lld |
| `scootlock` | 1963, now 1958 | 1831 | 1640 | 1725 | `3`, **still larger than Rust's** |

The other five were smaller already (kB, Blood and Rust): `scoot` 5094 and 11440, `scootbar` 2517 and 3544,
`scootnotify` 2060 and 2364, `scoot-look` 1232 and 1316, the portal 332 and 791; `scootlock-check` 169,
which Rust has inside the lock. Rust's are the release builds of eb2856898.

For the lock no level wins everywhere (medians of 8, CPU): start 12.6, 13.3 and 14.7 ms for `3`, `2` and `s`, Rust 14.5; a key
266, 276 and 293 us, Rust 449. Of its code 433 kB read pictures, 220 kB are TOML and 102 kB its own, so
leaving out picture formats is the way. `--lto` changes nothing.

## For CI

No job builds or tries these packages yet. What one needs, with times on vm2 (4 jobs, shared machine; not tried on a GitHub runner):

| Job | Runner | Does | Time here |
|---|---|---|---|
| packages, arm64 | `ubuntu-24.04-arm` | builds `.arm64`, then `distro.sh` with `debian12 ubuntu24 debian13 fedora43` | 104 s, then 44 to 93 s each |
| packages, x86-64 | `ubuntu-24.04` | builds `.amd64`, then the same four and `arch`, without qemu | build the same; systems not known |
| tests, x86-64 | `ubuntu-24.04` | `blood check` and `blood test`, as the `blood` job does on arm64 | not known; under qemu about 25 minutes |

- The two x86-64 jobs would be the first time a real x86-64 processor runs any of this. The 14 tests that only qemu fails should pass.
- Each needs Nix and the step of the `blood` job that allows user namespaces. Ubuntu 24.04's check needs
  `/dev/dri/renderD128` or its X program does not start (below); a runner has none, so that check would fail there.
- Path filter: `nix/blood-distro.nix` and `nix/blood-portable-cc.nix` now run only the flake check. The new jobs should run for
  them, for `blood/`, `nix/blood*.nix`, `packaging/`, `resources/` and `blood/bench/distro*`.
- **Safe to cache**: Blood's downloads (`~/.cache/blood/pkgs`), the container images, and Nix's fixed downloads: the Debian files
  and the compiler, each checked by hash. **Never**: `BLOOD_DB` or `.blood`, nor `STORE/kept-*` of `distro-tests.sh`
  between commits. A Nix output of ours is built from an empty store, so one job may hand it to another of the same commit.
- The planted bugs take 30 runs of up to 3 minutes: by hand, or at night.

## What Blood made better

- Both architectures and three formats come from one build on one machine, with no container and no toolchain
  of each distribution. Rust's are built in a container of each distribution.
- A forgotten library ends the build for all three formats, also one that is only opened by name. Rust's `.deb`s
  ask `dpkg-shlibdeps` for the linked ones; those opened by name are kept by hand.
- There is a package for the lock, with its PAM file. Rust has none for any of these systems.
- On Arch, removing the login screen also removes its empty folder. Rust's leaves it.

## What Blood made different

- One package file fits Debian 12 and later, and Ubuntu 24.04. An older glibc than 2.36 is refused when installing.
- `scoot-blood` needs `scootbg-blood` of exactly its version.
- The Rust packages' `README.Debian` files are not in ours.

## Bugs found in Blood's programs and packages, and fixed

**The first notification was lost** when the bus started `scootnotify` for it: the bus hands over that call
before it grants the name, and the daemon threw it away. The sender waited in vain (3 of 3; Rust answers 3 of 3).
Such calls are now put off and heard (`scoot-dbus/later.blood`).

**With only the lock installed, no password with a dead key could be typed.** libxkbcommon reads the table that makes "é"
of two keys from another package and does not ask for it: it was missing on Debian 12 and 13, Ubuntu and Fedora. The
login screen had it only through cage. Both now name it, as do the other three programs that read it, and the build compares.

## Found in the Rust programs too, not fixed

**X programs do not start under Ubuntu 24.04's Xwayland (23.2) where there is no `/dev/dri`**, as in most
containers. Both scoots then announce dma-bufs with device 0, and that Xwayland aborts. Debian 12's, Debian 13's and
Fedora's do not. The Ubuntu check therefore gets a render node. It touches computer use in a container.

## Still missing

- No signing, no package repository, no release job, no PKGBUILD for the AUR. Nothing builds these in CI.
- openSUSE was not tried. Rust has a check for it.
- A real GPU, a seat of its own and a login were not tried on these systems.
- That a program *started* by name is in the table is only checked one way: a new one that nobody wrote
  down is not noticed. For libraries it is checked both ways.
- The Nix packages do not carry the licenses of Blood's runtime and libraries; these do.
- When Blood moves to another release, the build asks for that release's licenses by hand.