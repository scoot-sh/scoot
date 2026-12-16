# scoot

scoot is a Rust/Smithay Wayland compositor: lightweight, fast and
beautiful, niri-like scrolling columns, full IPC so an agent can do computer
use in a VM, and able to run with no GPU (inside linuxserver webtop, nested
in pixelflux's Smithay compositor via `/defaults/startwm.sh`). Later it
should also drive macOS window layout through the Accessibility API.

`scripts/check-repo-rules`, `scripts/check-ci-filters.py`,
`scripts/check-release-plz-crates`, `scripts/check-pr-title` and the CI
jobs enforce the mechanical rules; this file holds what no check can catch.

## Fixed decisions

- **Computer use and daily use both count** (user, 2026-09-12). A candidate
  item says which one it serves; neither silently wins. This picks *what*
  to build, not how carefully.
- **Never put the user's own setup at risk.** Real hardware means
  `--nested` first, then a `--tty` session the user can leave by VT switch.
  Deploying scoot onto the user's primary machine needs their explicit
  confirmation, scoped to what they asked.
- **The default is the product** (user, 2026-11-29). With zero settings,
  the whole desktop must look great together. Judge every visual PR by a
  full-desktop default screenshot (no config, two or three windows, the bar
  and the popups the change touches), posted for afterglow and linen.
- **Lab == native** (user, 2026-11-29). A design change lands in the lab
  (`lab/src`, `lab/LOOKS.md`, `lab/README.md`) and the crates in the same PR,
  and the lab's fidelity list names every difference left: a gap in
  `lab/src/fidelity/gaps/`, an approximation in
  `lab/src/fidelity/approximations/`. Visual PRs post lab
  and native previews side by side, and review checks they match.
- **MIT.** niri (GPL-3.0) and OmniWM (GPL-2.0-only) may inspire design; never
  copy their code or assets, cursor themes included.
- **GPU-free is a hard requirement.** Backends: headless, nested, tty. `auto`
  picks pixman wherever there is no GPU stack; an explicit `cpu` or `gpu`
  wins. Prefer CPU-friendly, damage-limited redraws.
- **`scoot-core` stays platform-independent** (events and actions in,
  arrangement out; no Wayland, no I/O), for the future macOS adapter. Don't
  change it without a measured reason.
- **Smithay is a pinned scoot-sh fork** (rev in `crates/scoot/Cargo.toml`,
  carried commits in `dev/forks.md`). Check claims about Smithay against
  that rev's source (`~/.cargo/git/checkouts/smithay-*/<rev>`), not general
  knowledge.
- **Dependency fixes go in scoot-sh forks, never upstream** (user,
  2026-09-24). No agent opens upstream PRs, issues or comments. A fork is
  the last resort: its `dev/forks.md` entry, in the same PR, lists the
  scoot-side alternatives and why each failed, checked against source.
  "The fork was simpler" is not a reason.
- **"Compositor", not "window manager"**, in `README.md`, crate descriptions
  and `--help` text. `scoot-core`'s description ("window management state
  and layout") is the exception.
- **Prefer a Wayland protocol standard** over a bespoke one unless it
  doesn't fit (`ext-workspace-v1` over wlr). `scoot-ipc` covers only what is
  scoot-specific: input injection, screenshots, window and action queries.

## Engineering standards

Speed and efficiency, correctness and loose coupling come before visual
polish. If polish costs performance, correctness or coupling, it waits.

- No heap allocation on hot paths (input dispatch, the render loop, IPC
  dispatch): build buffers once and update them in place.
- A plausible crash, hang or panic is as serious as data loss: a compositor
  crash takes every client's unsaved work with it.
- Handle the edges: zero or one window, output edges, malformed input,
  hardware and session failures, events at their real maximum rate.
- Benchmark before and after any hot-path change, asked for or not.
- **Never defer a user-facing harm to a later stage** (user, 2026-09-19).
  If a change can disconnect a client, lose work or wedge a session, fix it
  or put it behind a flag that cannot reach the harm. First establish that
  the harm is real: an alarming test name is a reason to measure, not a
  verdict.
- Keep modules small, tests in their own file. A feature is done after
  build, test, bug bash, optimize, benchmark and independent review.
- **Docs land in the same PR** as the feature: every new or changed config
  option, keybinding, CLI flag or IPC request goes on the site
  (`site/OUTLINE.md` maps the sections). `README.md` changes only when what
  scoot is or does changes. Write plainly; history and internals go in
  `dev/` or the PR. The `update-docs` skill covers rewrites.
- Name tests, files and functions for what they do, never after an issue or
  PR number. Cite an issue or doc by its Linear URL.

## Review and merge

- **Independent review is a real gate.** Run `scoot-reviewer` (or an
  equally rigorous pass) before any merge. Re-run build, tests, clippy and
  fmt yourself; a "tests pass" report is a claim. Trace every new or
  changed field or flag through each place it is read or written.
- **Merging is delegated** (user, 2026-09-12). Once you have read the
  reviewer's diagnosis and it is clean, or its findings are fixed and
  re-verified, merge without asking. A blocking finding, a red run or a
  review that could not verify something important means don't merge, and
  say why.
- `.claude/` is protected from agent writes in normal mode. The user edits
  it, or a bypass-mode session may for the task at hand. When the user must
  paste a command, likely from a phone, keep it to one line and ask them to
  verify the result.

## Verification

For a compositor change, every time:

```sh
devenv shell -- soft-egl cargo nextest run --workspace
devenv shell -- cargo clippy -p scoot --all-targets -- -D warnings
devenv shell -- cargo fmt --check -p scoot
devenv shell -- scripts/smoke-test.sh   # MODE=--nested under a host compositor
```

scootbar and scootbg: `crates/scootbar/TESTING.md`,
`crates/scootbg/TESTING.md`.

For a crate ci.yml lints with `scripts/clippy-features`, run
`devenv shell -- scripts/clippy-features <pkg>` to lint every feature set
as CI does; leave scootbar's ~40 builds to CI.

Run `scripts/pre-push` before every push (or `--install-hook`): the quick mechanical checks (`dev/README.md`). Where `.claude/settings.json` has the `scripts/pre-push-claude-hook` hook, an agent's `git push` runs it first.

- **nextest is the runner** (user, 2026-09-19). CI's gated one-process
  `cargo test` pass runs in the merge queue (for the changed packages), on
  main, nightly and dispatch, not on PRs. A queue group, main or nightly that
  fails it on a commit whose PR was green has a shared-process bug, not a
  flake; `cargo test` on the branch reproduces it.
- A test that writes a script or binary and then runs it writes it with
  `scoot_rt::test_support::write_executable`, never `fs::write` plus
  `set_permissions`: under one-process `cargo test`, a fork in another
  test thread keeps the write descriptor and the run fails "Text file busy".
  `scripts/check-repo-rules` flags the pattern in test files; a function
  whose file is never run says so with `// repo-rules: not-run`.
- **Hardware evidence is a cache keyed by commit.** The implementer records
  exact commands, the SHA and raw output, not a summary. The reviewer checks
  the SHA first: if the code changed, redo the evidence for what it
  touched; if not, re-run the riskiest scenario live and audit the rest.
- **Nix evidence has three traps.** A fresh worktree can serve `main`'s
  cached derivation for the same file set, so pass `--option eval-cache
  false` to any `nix` command whose result is evidence. To inspect a
  module's rendered config or an eval-time assertion, use `nix eval` or
  `nix derivation show`, not `nix build` of the check. The
  `aarch64-darwin.scoot-modules` check is reduced: its bar and
  notification sections are `lib.optionals isLinux`, so a Darwin pass is
  not evidence for them. And `.#docs-site` builds only on x86_64-linux
  (the `scoot-design-lab-pnpm-deps` FOD hash differs on macOS and on
  aarch64), so do not build it on the Mac or the aarch64 builder; CI's
  Docs site job is the gate.

## Dev environment

`devenv shell` and `nix develop` share `nix/dev-shell.nix`; change the shell
there. On a box with no Nix, `scripts/devenv-bootstrap.sh` installs Nix and
devenv. For Claude Code on the web, set the environment's setup script to
`cd /home/user/scoot && bash scripts/devenv-bootstrap.sh`.

```sh
devenv shell -- cargo build --workspace
target/debug/scoot --headless --outputs 2 -- foot   # drive with `scoot msg`
```

- `soft-egl` runs one command on Mesa's software EGL, as CI does. Never
  export it shell-wide, and run the smoke test without it. A local smoke
  run doesn't prove the GPU-free path; CI's smoke step does.
- As root, permission bits don't bind: a permission-based test must probe
  that premise and skip, as `config::tests::an_unwritable_parent_is_a_loud_refusal` does.
- `devenv.yaml` uses shallow `git+https` inputs because the web sessions'
  proxy refuses GitHub tarballs; `nix develop` there needs
  `--override-input nixpkgs 'git+https://github.com/NixOS/nixpkgs?rev=<rev>&shallow=1'`.
- kache (`SCOOT_KACHE=1`, `dev/kache.md`) shares compiler output across
  worktrees. **Never run `kache init`**: it rewrites the machine's cargo and
  shell config.

## Backlog

Linear, team YAC. Every scoot issue has the App label `scoot` and one
Component label: `compositor`, `scootbar` or `scootbg`. Active work sits in
a `scoot:` project; plans, specs, research and spikes are docs under
[scoot](https://linear.app/yackey-labs/document/scoot-c973b50a80c4). Move an
issue to Done when its PR merges. The `backlog` skill has the queries.

## Commits and CI

- Conventional Commits, `type(scope): summary`. Types: `feat`, `fix`,
  `perf`, `refactor`, `docs`, `test`, `build`, `ci`, `chore`. The scope is
  the package name (`scoot`, `scootbar`, `scoot-ipc`, ...), several
  comma-separated, or `nix`, `ci`, `docs`, `deps`, `claude`, `lab`. PR
  titles take the same form, since a squash makes the title the commit.
- release-plz builds the changelog from these, grouped by scope, so scopes
  must be accurate and `!` / `BREAKING CHANGE:` honest. Breaking means any
  binary's CLI, a config schema or an IPC protocol
  ([versioning](docs/versioning.md)). CI fails a PR title that leaves out
  a crate whose non-test files change, and only warns for other areas. The
  merge queue checks again, on the squash commit that lands.
- A new package adds its path filter to ci.yml's classify job, and a new
  crate its `release-plz.toml` entry, in the same PR. No package gets an
  always-run job.
- After merging, check main's runs too (`gh run list --branch main`): some
  jobs run only there.
- Never write `[skip ci]` in a commit message, even in passing: GitHub
  honors it anywhere.

## Agents and shared machines

- Roles live in `.claude/agents/`: `scoot-orchestrator` (delegate, gate,
  merge), `scoot-implementer` (one item, never merges), `scoot-reviewer`
  (never edits or merges). Delegate to fresh subagents, not forks. An agent
  that returns at once with no tool calls hasn't done the work.
- The local checkout lives at `code/scoot`: the dev VM's 9p share points
  there.
- `HANDOFF.md` (gitignored) holds short-lived session state; anything
  durable goes here, in Linear or in `docs/`.
- Two dev VMs may already be running (linux-builder on `:31022`, the scoot
  VM on `ssh -p 2222 dev@localhost`): check with `nc -z` before starting
  one, and don't restart or kill either unless the user asks. Setup and
  gotchas: `vm/README.md`.
- **The main checkout is shared.** Never run branch-mutating git
  (`checkout`, `commit`, ...) there while an implementer may be active; use
  a `git worktree` and remove it after. That holds for read-only agents too:
  hand a reviewer a diff or artifact, or its own worktree, never a commit to
  check out.
- Each worktree or extract builds with its own `CARGO_TARGET_DIR`, or cargo
  silently reuses the wrong binaries.
- Dispatching agents concurrently: put at least one in its own worktree, and
  have each check for other agents before claiming the `--tty` seat or
  trusting a benchmark. Disjoint file sets are not enough.
