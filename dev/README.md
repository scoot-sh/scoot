# Contributor tree (unpublished)

Material for maintainers and reviewers, not users: how to build and test
(below), CI's shape ([ci.md](ci.md)), the dependency forks
([forks.md](forks.md)), measurements ([benches/](benches/benchmarks.md)),
the scootbar and scootbg testing guides
([scootbar](../crates/scootbar/TESTING.md),
[scootbg](../crates/scootbg/TESTING.md)), how to make the promo screenshots
and clips ([promo-shots.md](promo-shots.md)), re-pinning the docs site's
and the lab's pnpm deps ([pnpm-deps-hash.md](pnpm-deps-hash.md)), why
`scootui` links libxkbcommon
([scootui-keyboard-link.md](scootui-keyboard-link.md)), how the design lab's
wallpaper engine draws, prices and checks a scene
([lab-wallpaper-engine.md](lab-wallpaper-engine.md)), and the pitfalls
agents have hit in this repo ([agent-pitfalls.md](agent-pitfalls.md)). It is never deployed, and a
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
default build links no GPU stack, `nix fmt` and `nix flake check`. Jobs are
split by path, so a change to one app runs that app's jobs and its
integration tests on headless scoot and sway;
shared files (`Cargo.*`, `flake.*`, `nix/`, `.github/`, anything unlisted)
run everything. [ci.md](ci.md) says why the jobs are shaped as they are.
Build and test steps run through `nix develop`, so the flake stays the only
dependency list. Packages (`nix build`) build on merge to main in
`nix-build.yml`, not per PR.

### Before you push

`scripts/pre-push` runs the quick checks CI fails pull requests on most:
the repository rules, the PR title, `nix fmt` and `cargo fmt` on what
changed, the fuzz lockfiles, the CI path filters and release-plz's crate
list. It does not cover the lab or actionlint. It looks only at files
changed since `origin/main` (committed or not) and takes a few seconds.
The full suites stay in CI. When a crate that ci.yml lints with
`scripts/clippy-features` changes (more than its Markdown), it prints a
reminder (a `warn` line, never a failure) to run
`scripts/clippy-features <pkg>`, which lints every feature set as CI
does; scootbar's matrix is about 40 builds, so CI runs that one.

```sh
scripts/pre-push                           # check this branch
scripts/pre-push --title 'fix(scoot): x'   # and the PR title you will use
scripts/pre-push --install-hook            # run it on every `git push`
scripts/pre-push --quick                   # skip the check scripts' own tests
```

The PR title check uses `--title` or `SCOOT_PR_TITLE`
(`SCOOT_PR_TITLE='fix(scoot): x' git push` for the hook). Without either,
a one-commit branch's subject is its title and is enforced; on a branch
of several commits the last subject is checked but a mismatch only warns.

| Exit | Meaning |
|------|---------|
| 0 | every check passed |
| 1 | a check failed; its output follows its `FAIL` line |
| 2 | the gate cannot run, for example no merge base with `origin/main` |
| 3 | nothing failed, but a check was skipped because its tool is missing |

Run it inside `devenv shell` for the pinned `cargo`, `rustfmt` and
`nixfmt`. In a git worktree `nix fmt` can fail to read the checkout; the
gate then uses `nixfmt` from `PATH`, and skips the step if there is none.

Run by hand, the gate checks the working tree, uncommitted edits
included. The hook checks what you push, so it refuses a push while the
checkout has uncommitted changes or untracked files, or of a branch other
than the one checked out: commit, `git stash -u`, or check that branch
out first.

The hook is installed only when you ask, into the checkout's hooks
directory, so it covers every worktree. It blocks a push on exit 1 or 2
and lets one through on exit 3, printing what it skipped.
`git push --no-verify` bypasses it; to remove it, delete the file
`--install-hook` printed.

#### Agents: the Claude Code hook

`scripts/pre-push-claude-hook` runs the gate before every `git push` a
Claude Code agent's Bash command makes, in the checkout the push runs in,
so worktrees and cloud sessions are covered without a git hook. It passes
`--quick`, which skips the check scripts' own test suites (CI runs them)
and keeps every check, so a push waits about two seconds. A failed check
blocks the push and shows the agent the gate's output; a skip or a
warning does not. Commands with no `git push` pass at once, and so does
`git push --no-verify`. If the hook cannot read its input or the gate
cannot run, the command goes ahead and the hook says why.

It goes in `.claude/settings.json`:

```json
{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Bash",
        "hooks": [
          {
            "type": "command",
            "if": "Bash(git *)",
            "command": "${CLAUDE_PROJECT_DIR}/scripts/pre-push-claude-hook",
            "args": [],
            "timeout": 300
          }
        ]
      }
    ]
  }
}
```

The `if` filter keeps Claude Code from starting the hook for commands
that run no git; a push hidden from it, such as `bash -c 'git push'`, is
not checked. The hook stops the gate after 240 seconds
(`SCOOT_PRE_PUSH_HOOK_TIMEOUT`) and lets the push go.

A green check is not full coverage: a GitHub runner has no seat, VT,
`/dev/dri` or GPU, so `--tty`, `--nested`, every GPU path and performance
work stay manual on the dev VM ([`vm/README.md`](../vm/README.md)).
