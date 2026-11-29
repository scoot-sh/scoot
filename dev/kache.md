# kache: one compiler cache for every worktree

[kache](https://github.com/kunobi-ninja/kache) is a content-addressed
`rustc` wrapper. A unit compiled once, in any worktree or target
directory on the box, is restored instead of recompiled everywhere else.
The dev shell wires it up on request; nothing changes unless you ask.

```sh
SCOOT_KACHE=1 devenv shell -- cargo build --workspace
SCOOT_KACHE=1 nix develop     # the same, for an interactive shell
```

## When to use it

- **Several worktrees of this repository**, each with its own
  `CARGO_TARGET_DIR` (which every worktree still needs, see `CLAUDE.md`).
  kache shares the compiler outputs between those target directories; it
  does not let two worktrees share one.
- **Agents**, which create a fresh worktree per task: the second and later
  worktrees build from the cache instead of from scratch.

For one checkout and one target directory, cargo's own incremental build
already does the job, and kache only adds its side effects.

## What it does to your environment

`SCOOT_KACHE=1` makes the shell export five variables, and nothing else:

| Variable | Value |
|---|---|
| `RUSTC_WRAPPER` | nixpkgs' kache (`nix/dev-shell.nix`); fetched from the binary cache on first use |
| `KACHE_CACHE_DIR` | `${XDG_CACHE_HOME:-~/.cache}/scoot-kache`, or your own value if already set |
| `KACHE_RUNTIME_DIR` | `$KACHE_CACHE_DIR/run` (the daemon's socket) |
| `KACHE_CONFIG` | `nix/kache.toml` |
| `KACHE_HOST_CONFIG` | empty: `/etc/kache/config.toml` is not read |

`nix/kache.toml` turns off every daemon job that deletes or rewrites files in
a target directory: the daemon finds the other worktrees' target
directories on the box, and those belong to whoever is building there.

**Never run `kache init`.** It writes `rustc-wrapper` and an `[env]` table
into `~/.cargo/config.toml` and PATH shims into `~/.bashrc` and
`~/.profile`, so every cargo build on the machine, inside or outside this
repository, goes through kache with its default config (which does delete
target directories). The dev shell needs none of it.

## Side effects

- **A background daemon.** The first wrapped compile starts `kache daemon`,
  which outlives the shell and exits after a quiet spell. Stop it with
  `SCOOT_KACHE=1 devenv shell -- kache daemon stop`.
- **Remapped debuginfo paths.** kache adds `--remap-path-prefix`, so
  dependency paths in debuginfo and panic messages read `/kache/.cargo/...`
  rather than `~/.cargo/...`. Point a debugger's source map there if it
  cannot find a dependency's source.
- **Read-only hardlinks in the target directory.** On a filesystem without
  reflinks (ext4), restored rlibs are read-only hardlinks into the cache.
  Build a target directory either always with kache or always without it:
  switching rebuilds every unit anyway (`RUSTC_WRAPPER` is part of cargo's
  fingerprint), and a build without kache may fail to overwrite a
  read-only file. `cargo clean` first when you switch.
- **Disk.** The cache is capped at kache's default, 5% of the volume
  (5-100 GiB). A hardlinked entry shares its blocks with the target that
  uses it, so deleting either alone frees nothing.

## What hits, and what misses

Every unit hits from a warm cache except `scoot-version`, whose build
script watches the worktree's own `HEAD`
(`crates/scoot-version/build_label.rs` says why it is a crate of its own):
it recompiles in each worktree, and the same label is the same bytes, so
the binaries built on it still hit. A different commit is a different
label, and then `scoot`, `scootbg` and `scootbar` recompile, as they do
without kache.

`kache stats` shows the hit rate; `kache explain <crate>` says why a crate
missed.

## Clearing the cache

```sh
SCOOT_KACHE=1 devenv shell -- kache daemon stop
rm -rf "${XDG_CACHE_HOME:-$HOME/.cache}/scoot-kache"
```

Target directories built from it keep working: their hardlinks keep the
data. `kache clean` frees space selectively; see `kache clean --help`.
