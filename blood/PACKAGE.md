# Packages, the switch and CI

How the programs in Blood are built, named, installed and checked. Packages for other distributions: `DISTRO.md`; sizes: `SPEED.md`.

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
    blood/bench/version.sh           # what a build is called
    blood/bench/package-plants.py    # the planted bugs
    nix build .#legacyPackages.x86_64-linux.scoot-blood-vm    # the login test, with KVM
    nix build .#legacyPackages.aarch64-linux.scoot-blood-vm-slow    # the same without KVM, about 10 minutes


## The login test

A test machine with the real greetd, cage, PAM, logind and systemd, and a made-up user. It shows the
login screen, has a wrong password refused, logs in, checks logind's session and the user's targets,
finds the bar and a terminal on the screen, types into it, locks, has a wrong password refused again,
unlocks, logs out, kills the login screen once and sees it come back, and looks for passwords and
crashes in the journal. It takes seven pictures. With lld it ran once, on 928f0c9a9, did all of this, and failed at its last
check, for crashes: `cage` had aborted in the first seconds, before the machine had a keyboard. The check now counts from the
restart that follows; it has not run since. One round needs 2 GB of memory and 45 MB of disk beyond what the build has.

When greetd starts before the kernel has a screen, cage ends and
the text login takes over, as it is meant to. On this slow machine the test therefore starts greetd
once more when the devices are there.


## What holds

- Two builds of all programs give the same bytes, and no package holds the compiler or clang: `bench/package.sh` looks.
- A program's level (`--opt`) is in `nix/blood-apps.nix`: `2` for scootbg and the launcher, `s` for the login screen, `3` for the others.
  `s` reads PNGs slower, and for the lock no level wins everywhere. `--lto` changes nothing.
- An edit builds all programs again under Nix, where Rust's packages are built one by one.
- The compiler knows itself by its own file, so it runs under bwrap with a loader where it expects one. CI must allow
  user namespaces for that.
- The CI job starts only for `blood/` and the files that build it.
- The lock and the login screen say in one line that no screen reader is there, also when nobody asked for one.

## Which processors

`BLOOD_CPU` decides. Blood's own default asks for more than Rust's build does:

| | Default | Here (`generic`) |
|---|---|---|
| x86-64 | `x86-64-v3`, AVX2: Intel from 2013 on, not older Atoms and Celerons | any x86-64 |
| arm64 | ARMv8.2 with dot product and LSE, so no Raspberry Pi 4 | any ARMv8 |

The packages take `generic`. What that costs in speed, and what it is for: `DISTRO.md`. On x86-64 a name that Blood
does not know becomes v3 without a word; on arm64 it is an error.
