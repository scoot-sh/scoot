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
dev-only push starts no workflow. Planning lives in Linear (the
`backlog` skill); the user reference is the site, https://www.scoot.sh/.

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
it (no CI job runs on a Mac), so the Rust Mac client build can break unnoticed
between releases. The one in Blood, which the flake installs there, is
compiled in CI all but the last step (`blood/PACKAGE.md`, "On a Mac"). The same applies to anything else that walks the whole
workspace on a Mac: rust-analyzer's `check.overrideCommand` (or its
`cargo.extraArgs`) takes the same `--exclude` flags, and so does
`cargo doc --workspace`; `cargo metadata` is unaffected.

For `blood/` there is a second shell, the same one with the Blood compiler:

```sh
nix develop .#blood             # Linux or macOS; then blood check, in blood/
scripts/update-blood            # move it to the newest release of Blood
```

`scripts/update-blood` writes the version and hashes into `nix/blood.nix`, locks
Blood's packages again and checks the code; give it a version to take that one.

What Blood keeps lies in `~/.cache/blood`: compiled code that all checkouts share, at
most 2 GB, and a store for each checkout, at most 4 GB together. The shell and our
scripts see to both; `scripts/blood-trim 0` frees all that is not in use. A
`.blood` folder in `blood/` is from before Blood 0.0.23, and nothing reads it: delete it.

That shell also has [bloodtest](https://github.com/steveyackey/bloodtest), which runs
only the tests that your edits can reach, in Rust, TypeScript, Python, Lean and TLA+:

```sh
bloodtest list                  # what would run, and why
bloodtest crates/ lab/          # run it, below these folders only
bloodtest list --since main     # what this branch can have broken
```

For `blood/`, what you report still comes from `scripts/blood-test`
(`blood/TESTS.md`). bloodtest runs there too: name packages (`bloodtest
blood/scootbar`), and stay in this shell, as its own has too long a `TMPDIR`.
Both are for your desk; CI decides by `ci.yml`'s own filter, and watches how
bloodtest would have chosen (`dev/ci.md`). A change to a look makes
bloodtest run everything. Where it cannot tell what a test reads it runs that test at
every edit; `bloodtest.rules` says it for a few, and must name all that they read.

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

Never export the variables `soft-egl` sets (`LD_LIBRARY_PATH` and
`__EGL_VENDOR_LIBRARY_DIRS`) shell-wide. A local smoke run doesn't prove the
GPU-free path; CI's smoke step does.

To build and drive scoot by hand:

```sh
cargo build --workspace
target/debug/scoot --headless --outputs 2 -- foot   # drive with `scoot msg`
```

## Verifying a change

For a compositor change, every time:

```sh
devenv shell -- soft-egl cargo nextest run --workspace
devenv shell -- cargo clippy -p scoot --all-targets -- -D warnings
devenv shell -- cargo fmt --check -p scoot
devenv shell -- scripts/smoke-test.sh   # MODE=--nested under a host compositor
```

scootbar and scootbg have their own:
[`crates/scootbar/TESTING.md`](../crates/scootbar/TESTING.md) and
[`crates/scootbg/TESTING.md`](../crates/scootbg/TESTING.md).

For a crate ci.yml lints with `scripts/clippy-features`, run
`devenv shell -- scripts/clippy-features <pkg>` to lint every feature set
as CI does; leave scootbar's ~40 builds to CI.

## devenv

`devenv shell` gives a shell with the same contents (both read
`nix/dev-shell.nix`; change the shell there), and enters faster once warm
because devenv caches its evaluation. `scripts/devenv-bootstrap.sh`
installs single-user Nix and devenv on a disposable Linux box that has
neither (a container, a Claude Code on the web session); on a machine that
already has Nix, install devenv the usual way. For Claude Code on the web,
set the environment's setup script to
`cd /home/user/scoot && bash scripts/devenv-bootstrap.sh`.

`devenv.yaml` uses shallow `git+https` inputs because the web sessions'
proxy refuses GitHub tarballs; `nix develop` there needs
`--override-input nixpkgs 'git+https://github.com/NixOS/nixpkgs?rev=<rev>&shallow=1'`.

`SCOOT_KACHE=1 devenv shell` (or `SCOOT_KACHE=1 nix develop`) also routes
rustc through kache, a compiler cache shared by every worktree on the box:
[kache.md](kache.md). Never run `kache init`: it rewrites the machine's
cargo and shell config.

## Nix evidence

Three traps when a `nix` result is evidence:

- A fresh worktree can serve `main`'s cached derivation for the same file
  set, so pass `--option eval-cache false` to any `nix` command whose
  result is evidence.
- To inspect a module's rendered config or an eval-time assertion, use
  `nix eval` or `nix derivation show`, not `nix build` of the check.
- The `aarch64-darwin.scoot-modules` check is reduced: its bar and
  notification sections are `lib.optionals isLinux`, so a Darwin pass is
  not evidence for them. And `.#docs-site` builds only on x86_64-linux
  (the `scoot-design-lab-pnpm-deps` FOD hash differs on macOS and on
  aarch64), so do not build it on the Mac or the aarch64 builder; CI's
  Docs site job is the gate.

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
changed since `origin/main` (committed or not, new untracked files
included, ignored ones not) and takes a few seconds. It never changes your
index or files.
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
| 1 | a check failed (`FAIL`) or could not finish (`died`); its output follows |
| 2 | the gate cannot run, for example no merge base with `origin/main` |
| 3 | nothing failed, but a check was skipped because its tool is missing |

Run it inside `devenv shell` for the pinned `cargo`, `rustfmt` and
`nixfmt`. In a git worktree `nix fmt` can fail to read the checkout; the
gate then uses `nixfmt` from `PATH`, and skips the step if there is none.

Run by hand, the gate checks the working tree, uncommitted edits and
untracked files included. The hook checks what you push, so it refuses a
push while the checkout has uncommitted changes or untracked files (not
ignored), or of a branch other than the one checked out: commit,
`git stash -u`, or check that branch out first. It lets a push of only
tags, notes or branch deletions through unchecked.

The hook is installed only when you ask, into the checkout's hooks
directory, so it covers every worktree. It blocks a push on exit 1 or 2
and lets one through on exit 3, printing what it skipped.
`git push --no-verify` bypasses it; to remove it, delete the file
`--install-hook` printed.

#### Agents: the Claude Code hook

`scripts/pre-push-claude-hook` runs the gate before each `git push` in a
Claude Code agent's Bash command, in the checkout it pushes from, so
worktrees and cloud sessions need no git hook. A failed check blocks the
command and the agent sees why; a skip or a warning does not.
`git push --no-verify` bypasses it, and a push of only tags or branch
deletions is not checked. If the push sends something other than what is
checked out, or the gate cannot run or takes over 240 seconds
(`SCOOT_PRE_PUSH_HOOK_TIMEOUT`), the push goes ahead with a note that it
was not checked.

The hook runs the gate with `--quick`: every check, but not the check
scripts' own tests, which CI runs. The gate sees the checkout as it is
before the command runs, plus the files a `git add` in it names, so fix
and push in separate commands: `cargo fmt && git push` is checked
unformatted, and a new file the command itself writes is named as not
checked. A `git checkout NAME` or `git switch NAME` before the push, where
NAME is not the current branch, makes the push not checked, even if NAME
is a file: restore files with `git checkout -- FILE`. If the PR title differs
from the commit subject, push with `SCOOT_PR_TITLE='...' git push`.

It is on when `.claude/settings.json` has this entry:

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
            "timeout": 300,
            "onFailure": "continue"
          }
        ]
      }
    ]
  }
}
```

`if` keeps Claude Code from starting the hook for commands that run no
git. It also hides a push inside another program's arguments, such as
`bash -c 'git push'` or `devenv shell -- git push`: those are not checked.
The hook also misses, without a note, a push in a quoted `$(...)` or
backticks or behind `eval` or `setsid`, and with `env -C` or `--git-dir`
it checks the directory the command runs in instead.

A green check is not full coverage: a GitHub runner has no seat, VT,
`/dev/dri` or GPU, so `--tty`, `--nested`, every GPU path and performance
work stay manual on the dev VM ([`vm/README.md`](../vm/README.md)).
