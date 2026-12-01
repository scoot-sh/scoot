# Contributor tree (unpublished)

You are a contributor; start here. This `dev/` tree holds the material
that is written for maintainers and reviewers, not users: how to build
and test (below), the dependency forks ([forks.md](forks.md)), dated
measurement prose ([benches/](benches/benchmarks.md)), spikes
([spikes/](spikes/scootbar/)), research notes
([research/](research/scootbar-research.md)), dated session handoffs
([handoff/](handoff/2026-11-29-design-push.md)) and designs for apps not
built yet ([design/](design/shell-apps.md): scootnotify, scootlaunch,
scootgreet). It is never deployed (no
link from the site nav, excluded from every `llms*.txt` bundle) and a
dev-only push starts no workflow. Backlogs (`docs/backlog/`,
`docs/scootbar/backlog/`, `docs/scootbg/backlog/`), `docs/roadmap/` and
`ROADMAP.md` stay in `docs/` per PR #447; the user reference lives on
the site (https://www.scoot.sh/).

# Developing scoot

Building, testing, and what CI checks. The engineering standards every
change is held to are in [`CLAUDE.md`](../CLAUDE.md).

## The dev shell

```sh
nix develop                     # every dependency, on Linux or macOS
cargo test --workspace          # Linux only: a Mac needs the excludes below
cargo nextest run --workspace   # Linux only; one process per test -- the required runner
```

On a Mac, leave out the crates that only run on Linux, the wallpaper
daemon and the bar (a build of either stops at scootbg-mem's "run on
Linux only"):

```sh
cargo check --workspace --exclude scootbar --exclude scootbg --exclude scootbg-mem --exclude scootui --exclude scoot-dbus --exclude scootnotify --exclude scootlaunch --all-targets
```

That is what the macOS CI job runs: the compositor crate with its Linux
halves cfg'd out (a Mac version is planned), the `scootctl` client library, `scoot-ipc` and
`scoot-core`. The same applies to anything else that walks the whole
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

| Crate | What it is |
|---|---|
| `crates/scoot-core` | the platform-independent layout engine (no Wayland, no I/O) |
| `crates/scoot-ipc` | the wire protocol and a client over it |
| `crates/scootctl` | the client library behind `scoot msg` |
| `crates/scoot` | the CLI and the Smithay-based compositor |
| `crates/scoot-version` | the version label `scoot`, `scootbg` and `scootbar` print (`0.7.24+5.g5c340a4`) |
| `crates/scootbg` | the wallpaper daemon |
| `crates/scootbg-mem` | the only `unsafe` code scootbg has (scootbar's `wl_shm` buffers too), plus, behind off-by-default features, the secret wipe and the locked secret region scootui's password entry uses |
| `crates/scootbar` | the status bar ([docs/scootbar/](../docs/scootbar/README.md)) |

[`vm/README.md`](../vm/README.md) sets up a Mac-native NixOS VM to run the
Linux-only half in.

## CI

Every pull request runs `.github/workflows/ci.yml`. It checks:

- the tests above (`cargo nextest`; `cargo test` runs on main, nightly
  and dispatch only, see [ci.md](ci.md)), `cargo fmt` and
  `cargo clippy -D warnings`;
- `scripts/smoke-test.sh` under `--headless`;
- an `ldd` check that the default build links no GPU stack
  (`libgbm`/`libdrm` are the live assertions; `libEGL`/`libGLESv2` are
  belt-and-braces, since both are `dlopen`ed and never appear in `ldd`
  either way);
- `nix fmt` over all tracked `.nix` files, and `nix flake check -L` (the
  Linux and macOS jobs each cover their own systems' outputs, modules and
  checks);
- a macOS `cargo check` of the workspace less scootbg, scootbg-mem and
  scootbar (above): the `scoot msg` client plus the compositor crate with
  its Linux halves cfg'd out. It runs on a change to those crates or to
  shared files, not on a scootbg- or scootbar-only one.

Build and test steps run through `nix develop` (the smoke test's own
tools come via `nix shell` pinned to the same lockfile), so the flake
stays the only dependency list.

**Jobs are split by path.** A change under `crates/scootbg/` or
`crates/scootbg-mem/` alone runs only scootbg's own job (fmt, clippy,
tests, a no-`libc`-crate check, the release size) plus scootbg's
integration tests: on a headless scoot, and on a headless sway from the
pinned nixpkgs for outputs coming and going, with colors and images
checked by real pixels on both, fractional scales included. A
compositor-only change skips scootbg's job. A change under
`crates/scootbar/` alone runs scootbar's own job (the same checks) plus
its integration tests on a headless scoot and sway
([scootbar/testing.md](research/scootbar-testing.md)); a `crates/scootbg-mem/`
change runs scootbar's too, since its buffers are scootbar's. Shared files
(`Cargo.*`, `flake.*`, `nix/`, `.github/`, and anything unlisted) run
everything.

**Packages build on merge, not per PR.** `nix build .#scoot .#scootbg` runs on every merge to main via
`.github/workflows/nix-build.yml`: it is a full release Smithay build the
cargo cache cannot reuse, so it would tax every push, and the every-PR
`flake check` already evaluates every output and runs the module suite.

**A green check is not full coverage.** A GitHub runner has no seat, no
VT, no `/dev/dri` and no GPU, so `--tty`, `--nested`, every GPU path and
all performance work stay manual on the dev VM. The workflow's header
says so in full.
