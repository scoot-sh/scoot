# Packages, the switch and CI

How the programs in Blood are built, named, installed and checked. Measured on 2026-12-24 on vm2
(aarch64, 12 cores shared with other work), Blood 0.0.22.

## What is there

| | Where |
|---|---|
| A true version, made at build time from Cargo.toml, the tag and the commit | `label.sh`, `scootkit/version.blood` |
| One package for each of the nine programs, and all under one roof | `nix/blood-apps.nix`: `.#scoot-blood`, `.#scootbar-blood` and so on, `.#scoot-blood-all` |
| The same names in the overlay and the flake's apps | `nix run .#scoot-blood -- --headless -- foot` |
| The switch, off by default, for NixOS and home-manager | `programs.scoot.blood.enable`, `nix/modules/blood.nix`; test: `nix/blood-tests.nix` |
| A login in a machine of its own | `nix/blood-vm-test.nix` |
| The CI job `blood`, its path filter and shell | `.github/workflows/ci.yml`, `nix develop .#blood-ci` |
| The compiler, with only the parts of clang that it calls | `nix/blood.nix` |

A package is built offline: Blood checks its dependencies against `package.lock`, Nix against the
hash in `nix/blood-apps.nix`. `scripts/update-blood`, run on Linux, writes that hash.

Run it:

    blood/bench/package.sh           # build twice, compare, versions, closures; --once builds once
    blood/bench/order-test.sh        # that old lists are counted; package.sh runs it too
    blood/bench/version.sh           # what a build is called
    blood/bench/package-plants.py    # the planted bugs
    nix build .#legacyPackages.x86_64-linux.scoot-blood-vm    # the login test, with KVM
    nix build .#legacyPackages.aarch64-linux.scoot-blood-vm-slow    # the same without KVM, about 10 minutes

## The login test

A test machine with the real greetd, cage, PAM, logind and systemd, and a made-up user. It shows the
login screen, has a wrong password refused, logs in, checks logind's session and the user's targets,
finds the bar and a terminal on the screen, types into it, locks, has a wrong password refused again,
unlocks, logs out, kills the login screen once and sees it come back, and looks for passwords and
crashes in the journal. It takes seven pictures. It passed twice from start to end, on earlier
code linked with the GNU linker. With lld it ran once, on 928f0c9a9, and did all of this, then failed at its last
check, for crashes: `cage` had aborted in the first seconds, before the machine had a keyboard. The check now counts from the
restart that follows; it has not run since. One round needs 2 GB of memory and 45 MB of disk beyond what the build has.

It found these, all put right:

| Fault | Failing case |
|---|---|
| The bar ended at once on a NixOS without a font package, and the lock drew no text: neither read fontconfig's files | `nix build .#scoot-blood-all.tests.fonts`, the check Rust's bar must pass |
| What a program of the session complained of went to /dev/null, so that was seen nowhere | a test in `scoot/server_tests.blood` |
| X programs had no Xwayland, which Rust's package brings | `package.sh`: "scoot does not bring Xwayland" |

Seen, and not a fault of Blood's: when greetd starts before the kernel has a screen, cage ends and
the text login takes over, as it is meant to. On this slow machine the test therefore starts greetd
once more when the devices are there.

## Proven

- `blood check`, and 1695 of 1695 tests from an empty store.
- Two builds of all programs give the same bytes.
- No package holds the compiler or clang.
- `--version` says the same as Rust's wherever there was a Rust binary to ask (not for the lock).
- 25 of 25 planted bugs are noticed (22 at first; three tests were made sharper).
- The trimmed toolchain gave the same bytes as the old one for 10 of 11 programs. `scootlock-check`
  differed. It is the one with C code; the cause was not proven.
- The repository's own checks pass: `check-ci-filters.py`, `check-repo-rules`, their tests
  (which need `python3` on the path to be 3.11 or newer; the Mac's own is not), actionlint.

## Measured

| | Blood | Rust |
|---|---|---|
| Compositor, first build | 52 s (load 15 to 25, 4 jobs) | 132 s |
| Compositor, after an edit | 11.0 s (median of 3; 4.4 to 14.7) | about 91 s |
| All packages with Nix, after any edit | 152 s (load 14 to 20) | not measured |
| Check, then all tests, from an empty store | 13 s, 78 s (4 jobs, load 10) | not comparable |
| Toolchain with dependencies | 632 MiB, 2.5 GiB before | not measured |

Rust's times were measured before, by others, and not taken again (132 s: `PORT.md`).

| Program | Blood, bytes | Rust, bytes | Blood's closure |
|---|---|---|---|
| scoot | 5,115,176 | 11,439,584 | 399 MB, of which Xwayland's is 389 |
| scootbar | 2,516,568 | 3,543,976 | 72 MB |
| scootbg | 1,974,104 | 2,102,200 | 85 MB |
| scootgreet | 2,104,792 | 2,118,744 | 72 MB |
| scootlaunch | 3,030,256 (the other systems' package) | 3,347,464 | 73 MB |
| scootlock | 1,958,424, **larger** | 1,725,424 | 97 MB |
| scootnotify | 2,059,736 | 2,364,400 | 72 MB |
| scoot-look | 1,232,344 | 1,315,640 | 51 MB |
| portal | 331,608 | 791,496 | 50 MB |

The Rust binaries are the release builds of eb2856898, not its Nix packages. Rust's closures were not
measured. The packages are linked with lld, which saves 65 to 393 kB a program against the GNU linker. Memory and CPU are in each program's own file.

CI: 5 to 7 minutes when nothing is cached, an estimate from the numbers above; it never ran on
GitHub. It starts only for `blood/` and the files that build it.

## The order of functions

The kernel maps 64 KB around every page of a program that is touched. A start runs a tenth of the
functions, but they lay all over the file, so nearly all of it was in memory. The linker now lays
those that a program runs at its start and in its common actions side by side, in the order of their
first call. The lists are in `order/`, one for each program; `nix/blood-apps.nix` hands them to lld.

    blood/bench/order.sh RUST_DIR            # trace all again, or: order.sh RUST_DIR scootbar

- **When to run it again:** when the build says so, before each release, and after a change to what a start or
  a frame runs. Each build counts the names of a list that are not in the program (`link.sh`) and warns
  above 1 of 100; `package.sh` repeats that, and on GitHub it becomes a warning of the job.
- **The warning comes late.** It sees functions that were renamed or removed, not new ones. Lists that
  were older by one merge, which changed how things are drawn, had 4 of 870 names gone for the launcher (no warning)
  and 13 of 685 for the notifications. They cost 131 to 513 KB in the switcher and 445 KB in the notifications.
- **What an old list costs:** nothing breaks. Each function of a start that the list lacks may cost 64 KB: with
  a tenth of the launcher's names taken out, half of the gain was gone.
- **Names are stable.** Between two versions of the launcher, 2542 of 2737 stayed. Three functions that
  were in both had another hash, since their types had changed.
- **On x86** the names of functions are the same: at most 4 of a list's are gone there. Only what the compiler
  makes for a type is called otherwise, so it is not counted. Memory on x86 was not measured.
- Two builds still give the same bytes. The size changes by less than 1 kB.
- **A profile (`--pgo`) gives less**, for the launcher 3233 KB where the order gives 2042 (20 of 20 rounds),
  and starts and keys are not to be told apart. Blood 0.0.22 also passes over a profile without a word when
  `BLOOD_CC` is set, as it is here.

What it gives in memory: `SPEED.md`.

## Which processors

`BLOOD_CPU` decides. Blood's own default asks for more than Rust's build does:

| | Default | Here (`generic`) |
|---|---|---|
| x86-64 | `x86-64-v3`, AVX2: Intel from 2013 on, not older Atoms and Celerons | any x86-64 |
| arm64 | ARMv8.2 with dot product and LSE, so no Raspberry Pi 4 | any ARMv8 |

The packages take `generic`. What that costs in speed, and what it is for: `DISTRO.md`. On x86-64 a name that Blood
does not know becomes v3 without a word; on arm64 it is an error.

## What Blood made better

- One table of programs is all there is to the packages: names, apps, overlay and the switch come from it.
- One build makes all programs from one store, so what they share is compiled once.

## What Blood made different

- An edit builds all programs again under Nix, where Rust's packages are built one by one.
- The compiler knows itself by its own file, so it runs under bwrap with a loader where it expects one.
  CI must allow user namespaces for that.

## Still shaped like Rust or missing

- Debian, Fedora and Arch packages are built from the same table: `DISTRO.md`. No CI job builds them.
- x86-64 ran only under qemu-user, never on a real machine: `DISTRO.md`.
- The login test is in no CI job. `blood lint` is not either: the tree has many old warnings.
- The lock and the login screen say in one line that no screen reader is there, also when nobody
  asked for one. It stands in the terminal after `scootlock`.

No bugs were found in Rust.
