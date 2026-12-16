# scoot

scoot is a Rust/Smithay Wayland compositor: lightweight, fast and
beautiful, niri-like scrolling columns, full IPC so an agent can do computer
use in a VM, and no GPU needed. Later it should also drive macOS window
layout through the Accessibility API.

`scripts/pre-push`, `scripts/check-repo-rules`, `scripts/check-pr-title`,
`scripts/check-ci-filters.py`, `scripts/check-release-plz-crates` and the CI
jobs enforce the mechanical rules; this file holds what no check can catch.
Building, testing and the dev shell: `dev/README.md`.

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
  `lab/src/fidelity/approximations/`. Visual PRs post lab and native
  previews side by side, and review checks they match.
- **MIT.** niri (GPL-3.0) and OmniWM (GPL-2.0-only) may inspire design; never
  copy their code or assets, cursor themes included.
- **GPU-free is a hard requirement.** Prefer CPU-friendly, damage-limited
  redraws.
- **`scoot-core` stays platform-independent**, for the future macOS
  adapter. Don't change it without a measured reason.
- **Dependency fixes go in scoot-sh forks, never upstream** (user,
  2026-09-24). No agent opens upstream PRs, issues or comments. A fork is
  the last resort: its `dev/forks.md` entry, in the same PR, lists the
  scoot-side alternatives and why each failed, checked against source.
  "The fork was simpler" is not a reason. Check claims about Smithay
  against the pinned rev's source (`~/.cargo/git/checkouts/smithay-*/<rev>`),
  not general knowledge.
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
  PR number.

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

Run the verification set in `dev/README.md` for every compositor change,
and `scripts/pre-push` before every push.

- **nextest is the runner** (user, 2026-09-19). The one-process
  `cargo test` pass runs only in the merge queue, on main, nightly and
  dispatch. If it fails on a commit whose PR was green, that is a
  shared-process bug, not a flake; `cargo test` on the branch reproduces it.
- **Hardware evidence is a cache keyed by commit.** The implementer records
  exact commands, the SHA and raw output, not a summary. The reviewer checks
  the SHA first: if the code changed, redo the evidence for what it
  touched; if not, re-run the riskiest scenario live and audit the rest.

## Commits and CI

- Scopes must be accurate and `!` / `BREAKING CHANGE:` honest: release-plz
  builds the changelog from them. What counts as breaking:
  `docs/versioning.md`.
- A new package adds its path filter to ci.yml's classify job in the same
  PR (an unknown path runs every job). No package gets an always-run job.
- After merging, check main's runs too (`gh run list --branch main`): some
  jobs run only there.

## Agents and shared machines

- Delegate to fresh subagents, not forks. An agent that returns at once
  with no tool calls hasn't done the work.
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
