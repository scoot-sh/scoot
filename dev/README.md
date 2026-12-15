# Contributor tree (unpublished)

Material for maintainers and reviewers, not users: how to build and test
(below), CI's shape ([ci.md](ci.md)), the dependency forks
([forks.md](forks.md)), measurements ([benches/](benches/benchmarks.md)),
the scootbar and scootbg testing guides
([scootbar](../crates/scootbar/TESTING.md),
[scootbg](../crates/scootbg/TESTING.md)), and how to make the promo screenshots
and clips ([promo-shots.md](promo-shots.md)). It is never deployed, and a
dev-only push starts no workflow. Planning lives in Linear (see
`CLAUDE.md`); the user reference is the site, https://www.scoot.sh/.

# Developing scoot

Building, testing, and what CI checks. The engineering standards every
change is held to are in [`CLAUDE.md`](../CLAUDE.md).

## The dev shell

```sh
nix develop                     # every dependency, on Linux or macOS
cargo test --workspace          # Linux only: a Mac needs the excludes below
cargo nextest run --workspace   # Linux only; one process per test -- the required runner
```

On a Mac, leave out the crates that only run on Linux:

```sh
cargo check --workspace --exclude scootbar --exclude scootbg --exclude scootbg-mem --exclude scootui --exclude scoot-dbus --exclude scootnotify --exclude scootlaunch --exclude scootgreet --exclude scootlock --exclude scoot-globalshortcuts-portal --all-targets
```

That checks the compositor crate with its Linux halves cfg'd out, the
`scootctl` client library, `scoot-ipc` and `scoot-core`. CI does not run
it (no CI job runs on a Mac), so the Mac client build can break unnoticed
between releases. The same applies to anything else that walks the whole
workspace on a Mac: rust-analyzer's `check.overrideCommand` (or its
`cargo.extraArgs`) takes the same `--exclude` flags, and so does
`cargo doc --workspace`; `cargo metadata` is unaffected.

On Linux the shell also carries what `scripts/smoke-test.sh` drives (`foot`,
`jq`, ImageMagick, `wayland-info`), sets `$XDG_RUNTIME_DIR` when the box has
none (a container, a CI runner), sets `LANG=C.UTF-8` when no locale is set at
all (`LC_ALL`, `LC_CTYPE` and `LANG` all empty; an explicit one, `C`
included, is kept), and provides `soft-egl`, which runs one command against
Mesa's software EGL the way CI runs the GLES tests:

```sh
soft-egl cargo nextest run --workspace   # without it the GLES tests fail on a GPU-less box
scripts/smoke-test.sh                    # without soft-egl: don't hand it Mesa
```

## devenv

`devenv shell` gives a shell with the same contents (both read
`nix/dev-shell.nix`), and enters faster once warm because devenv caches
its evaluation. `scripts/devenv-bootstrap.sh` installs single-user Nix
and devenv on a disposable Linux box that has neither (a container, a
Claude Code on the web session); on a machine that already has Nix,
install devenv the usual way.

`SCOOT_KACHE=1 devenv shell` (or `SCOOT_KACHE=1 nix develop`) also routes
rustc through kache, a compiler cache shared by every worktree on the box:
[kache.md](kache.md).

## The crates

Each crate's `Cargo.toml` `description` says what it is. `scoot` is the
compositor and its CLI, `scoot-core` the platform-independent layout engine,
`scoot-ipc` the wire protocol and `scootctl` the client library behind
`scoot msg`; the rest are the shell apps and what they share
([scootui](scootui.md)).

## CI

Every pull request runs `.github/workflows/ci.yml`: nextest, `cargo fmt`,
`cargo clippy -D warnings`, the headless smoke test, an `ldd` check that the
default build links no GPU stack, `nix fmt` and `nix flake check`, and the
macOS `cargo check` above. Jobs are split by path, so a change to one app
runs that app's jobs and its integration tests on headless scoot and sway;
shared files (`Cargo.*`, `flake.*`, `nix/`, `.github/`, anything unlisted)
run everything. [ci.md](ci.md) says why the jobs are shaped as they are.
Build and test steps run through `nix develop`, so the flake stays the only
dependency list. Packages (`nix build`) build on merge to main in
`nix-build.yml`, not per PR.

A green check is not full coverage: a GitHub runner has no seat, VT,
`/dev/dri` or GPU, so `--tty`, `--nested`, every GPU path and performance
work stay manual on the dev VM ([`vm/README.md`](../vm/README.md)).
