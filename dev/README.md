# Contributor tree (unpublished)

Material for maintainers and reviewers, not users: how to build and test
(below), CI's shape ([ci.md](ci.md)), what became of the dependency forks
([forks.md](forks.md)), measurements ([benches/](benches/benchmarks.md)),
how to make the promo screenshots
and clips ([promo-shots.md](promo-shots.md)), re-pinning the lab's pnpm
deps ([pnpm-deps-hash.md](pnpm-deps-hash.md)),
how the design lab's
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
nix develop            # Blood's compiler and every dependency, on Linux or macOS
scripts/blood-test     # every test; Linux (a Mac runs those of the client)
scripts/blood-build    # every program as it ships, into the folder it names
scripts/update-blood   # move the repository to the newest Blood that blood-nix has
```

`nix develop .#blood-ci` (Linux) is a smaller one with only what the programs
and their tests take, and CI's. On a Mac scoot is its client alone:
[`docs/PACKAGE.md`](../docs/PACKAGE.md), "On a Mac".
[`docs/README.md`](../docs/README.md) is where to start in the code, and
[`docs/TESTS.md`](../docs/TESTS.md) says what each test command proves.

The compiler comes from [blood-nix](https://github.com/steveyackey/blood-nix), an input of the
flake, pinned by commit: what it mends between two releases of Blood has no tag. `scripts/update-blood`
moves scoot to its newest commit, locks Blood's packages again and checks the code; give it a version
of Blood to take that one.

What Blood keeps lies in `~/.cache/blood`: compiled code that all checkouts share, at
most 2 GB, and the stores of each checkout, at most 5 GB together. The shell and our
scripts see to both; `scripts/blood-trim 0` frees all that is not in use. A
`.blood` folder in `blood/`, where the programs were until December 2026, is from before Blood 0.0.23, and nothing reads it: delete both.

On Ubuntu 24.04 and later the first `nix develop` stops with an error of `bwrap`: bloodtest, below, is
built with an older Blood that starts in a user namespace. `nix develop .#blood-ci` has no bloodtest and
needs none. For the full shell, allow them until the next start:
`sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0`.

That shell also has [bloodtest](https://github.com/steveyackey/bloodtest), which runs
only the tests that your edits can reach, in Blood, TypeScript, Python, Lean and TLA+:

```sh
bloodtest list                  # what would run, and why
bloodtest src/scootbar lab/   # run it, below these folders only
bloodtest list --since main     # what this branch can have broken
```

For `src/`, what you report still comes from `scripts/blood-test`
(`docs/TESTS.md`). With bloodtest name
packages, and stay in this shell, as its own has too long a `TMPDIR`.
Both are for your desk; CI decides by `ci.yml`'s own filter, and watches how
bloodtest would have chosen (`dev/ci.md`). A change to a look makes
bloodtest run everything. Where it cannot tell what a test reads it runs that test at
every edit; `bloodtest.rules` says it for a few, and must name all that they read.
It also says which data no test of Blood reads: a new kind of file outside `src/` that one does read has to be
taken out of those rules, and added to `bench/beside.txt`.

On Linux the shell also carries what `scripts/smoke-test.sh` drives (`foot`,
`jq`, ImageMagick, `wayland-info`), sets `$XDG_RUNTIME_DIR` when the box has
none (a container, a CI runner) and sets `LANG=C.UTF-8` when no locale is set at
all (`LC_ALL`, `LC_CTYPE` and `LANG` all empty; an explicit one, `C`
included, is kept).

To drive scoot by hand:

```sh
nix build .#scoot-blood-all
result/bin/scoot --headless --outputs 2 -- foot   # drive with `scoot msg`
```

## Verifying a change

For every change of a program, on Linux:

```sh
nix develop .#blood-ci -c bash -c '(cd src && blood check) && scripts/blood-fresh scripts/blood-test --timeout 60'
nix build .#scoot-blood-all.tests.smoke       # the finished programs, driven by scripts/smoke-test.sh
nix build .#scoot-blood-all.tests.site        # what the site says of flags and config keys
```

`scripts/smoke-test.sh` alone tries the programs in `result/bin`;
`MODE=--nested` runs it under a host compositor. The Nix builds and the
scripts in `bench/` compare and measure what a package's programs do
([`bench/README.md`](../bench/README.md)); a planted bug shows that
a test sees what it is for (`bench/plants`).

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

## The programs

Each folder in `src/` is a package, whose first lines say what it is.
`scoot` is the compositor and its CLI, `scoot-core` the platform-independent
layout, `scoot-ipc` the wire protocol and `scootctl` the client behind
`scoot msg`; the rest are the shell apps and what they share
([`docs/ARCHITECTURE.md`](../docs/ARCHITECTURE.md)).

## CI

Every pull request runs `.github/workflows/ci.yml`: `blood check` and every test
on arm64, the repository's rules, the lab, `nix fmt` and
`nix flake check`. Jobs are split by path; the packages, the login and lock
machines and x86-64 meet a change of the programs in the
merge queue, the other distributions at night. Shared files (`flake.*`, `.github/`, anything unlisted) run
everything. [ci.md](ci.md) says why the jobs are shaped as they are.
Build and test steps run through Nix, so the flake stays the only
dependency list. `nix-build.yml` builds the packages for the binary cache on
merge to main.

### Before you push

`scripts/pre-push` runs the quick checks CI fails pull requests on most:
the repository rules, the PR title, `nix fmt`, the CI path filters, Blood's
names and planted bugs, and Blood's tests where the shell has the compiler. It
does not cover the lab or actionlint. It looks only at files changed since
`origin/main` (committed or not, new untracked files included, ignored ones
not) and, without the tests, takes a few seconds. It never changes your index
or files. The full suites stay in CI.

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

Run it in the dev shell for the compiler and the pinned `nixfmt`. In a git worktree `nix fmt` can fail to read the checkout; the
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
and push in separate commands: `nix fmt && git push` is checked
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
