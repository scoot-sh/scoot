# Packages for Debian, Ubuntu, Fedora and Arch, and x86-64

The programs in Blood as `.deb`, `.rpm` and `.pkg.tar.zst`, for arm64 and x86-64, beside the Rust
packages in `packaging/`.

    nix build .#legacyPackages.aarch64-linux.scoot-blood-distro.arm64    # or .amd64; both build on either machine
    blood/bench/package/distro.sh result out debian12 fedora43 arch/amd64        # try them; Linux with user namespaces
    STORE=folder blood/bench/package/distro-tests.sh scootbar scoot              # the tests as x86-64 programs
    blood/bench/package/distro-plants.py                                         # the planted bugs
    blood/bench/package/processor-cost.sh DEFAULT GENERIC                        # what BLOOD_CPU=generic costs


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

In a clean system each (rootless containers), `bench/package/distro.sh` installs the lock by itself, then all nine, checks every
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

All on 928f0c9a9 with the dead keys' table added; the code after it was only built.

**The tests as x86-64 programs**, compiled by the x86-64 Blood compiler, all of it under qemu-user in Debian 13
(`bench/package/distro-tests.sh`): 1771 of 1789 pass. The 18 others say nothing about our programs:

- 4 of `scoot` need `/dev/udmabuf`, which a container does not have. They fail on arm64 in a container too.
  7 more passed there without having run, and fail since.
- 14 (5 in `scoot`, 5 in `scootkit`, 3 in `scootbar`, 1 in `scootlock`) meet the emulator. Each cause was shown by a
  small program: `posix_spawn` of a program that does not exist reports success, and returns before the child has
  its process group; `/proc/self/maps` opens as a memfd; `/proc/PID/stat` has 0 for the session.

**Planted bugs**: 30 of 30 caught, each once, over several states of the code (`bench/package/distro-plants.py`, and three in `bench/planted/distro.txt`): a dependency left out, a wrong loader,
a unit that is missing, a script that cannot start, files left behind, and so on.

**What x86-64 under qemu-user proves**: that the programs link, start, talk to each other and draw the
same there, and that the structures they hand to the kernel and to libraries fit x86-64 too. **What it does not**:
speed, graphics drivers, a seat, a login, races that only a real processor shows. No real x86-64
machine has run them.

**Old processors.** With `generic`, scoot, the bar, scootbg and scootnotify start on an emulated Cortex-A72
(Raspberry Pi 4), and scoot draws; built with Blood's default, all four end there with an illegal instruction.
On an emulated `qemu64`, which has no AVX, the eight packaged programs that were asked answer `--version`
and scoot draws.


**What `generic` costs**: nothing that could be measured on arm64 (`bench/package/processor-cost.sh`, 928f0c9a9, whose runs differ by a quarter).
On x86-64 it was not measured: there Blood's default is AVX2, so it may well cost something.

## For CI

The job `blood-distro` builds them and tries two systems on each processor, `blood-nightly.yml` all but one (`PACKAGE.md`, "CI").
On vm2 a build takes 78 to 104 s and a system 44 to 93 s.

- **Ubuntu 24.04 is left out:** its X program needs `/dev/dri/renderD128` (below), which a runner does not have. Try it by hand
  before a release.
- The x86-64 jobs are the first time a real x86-64 processor runs any of this. The 14 tests that only qemu fails should pass.
- Container images and the Debian files are fetched each time.
- `bench/package/distro-plants.py` runs at night, on arm64.


## What Blood made different

- One package file fits Debian 12 and later, and Ubuntu 24.04. An older glibc than 2.36 is refused when installing.
- `scoot-blood` needs `scootbg-blood` of exactly its version.
- The Rust packages' `README.Debian` files are not in ours.

- There is a package for the lock, with its PAM file. Rust has none for any of these systems.
- What reads dead keys names the package with libxkbcommon's table of them: the library does not ask for it, and without it no
  password with a dead key can be typed.

## X programs in containers

They do not start under Ubuntu 24.04's Xwayland (23.2) where there is no `/dev/dri`: both scoots then announce dma-bufs with
device 0, and that Xwayland aborts. Debian 12's, Debian 13's and Fedora's do not. The Ubuntu check therefore gets a render node.

## Still missing

- No signing, no package repository, no release job, no PKGBUILD for the AUR.
- openSUSE was not tried. Rust has a check for it.
- A real GPU, a seat of its own and a login were not tried on these systems.
- That a program *started* by name is in the table is only checked one way: a new one that nobody wrote
  down is not noticed. For libraries it is checked both ways.
- When Blood moves to another release, the build asks for that release's licenses by hand.
