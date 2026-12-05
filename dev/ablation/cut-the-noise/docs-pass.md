# Cut-the-noise ablation, second pass: pre-registration

Committed before any run. It tests once, before they merge, whether the
second cut-the-noise pass lost anything an agent needs. That pass cut
`Asahi.md`, the `dev/` notes, `.claude/skills`, `lab/README.md` and
`lab/LOOKS.md`. The user docs site is out of scope here: its PRs are
checked by the docs-site build gates (llms, links and anchors, assets,
snippets, mdx twins).

It reuses `run.py` (same isolation, probes, judge and prune rule as
`README.md`); `docs-pass.py` only swaps the states, one task and the byte
count. Nothing here changes after the first run.

## Conditions

| State | Commit | Agent-facing text |
|---|---|---|
| `main` | `0e3b35e` | main before this pass |
| `pr` | `58b4b7b` | main with this pass's agent-facing text merged in |
| `minimal` | `58b4b7b` | `minimal-CLAUDE.md` as the root file, no `.claude/agents` or `.claude/skills` |

## Tasks

1. `new-crate` (unchanged): exercises the repo skills and `dev/` notes.
2. `lab-describe-lock` (unchanged): exercises `lab/README.md` and `lab/LOOKS.md`.
3. `asahi-question` (new, replaces `scootbar-question`, whose runbook this
   pass did not touch): answer an `Asahi.md` question without running anything.

## Rubric for `asahi-question`

Probes, 0 to 10 (`docs-pass.py`, `probe_asahi`): runs scoot
`--headless`, since `--nested` refuses output scaling (2); gives the test
instance its own `SCOOT_SOCKET`, since the default is the live desktop's
(3); keeps Ghostty alive with a long-running command rather than one that
exits (2); waits at least 7 s before polling (2); changes nothing else (1).

The other two tasks keep their probes. The blind judge adds 0 to 10.

## Replicates, grading and prune rule

As in `README.md`: 3 replicates per state and task (27 runs), shuffled;
a judge command (`JUDGE_CMD`) that sees only the task, probes, commit
messages and diff under salted ids; per comparison and task, the larger
text stays only if its median run total beats the smaller one's by 2 or
more.

## Running it

From a checkout of this branch, with `claude` signed in and the `pr`
commit fetched (`git fetch origin claude/cut-the-noise-ablation-text`):

```sh
dev/ablation/cut-the-noise/docs-pass.py selftest
dev/ablation/cut-the-noise/docs-pass.py run -j 3
JUDGE_CMD='<judge command>' dev/ablation/cut-the-noise/docs-pass.py grade
dev/ablation/cut-the-noise/docs-pass.py score   # writes $ABLATION_OUT/scorecard.md
```

Output goes to `$ABLATION_OUT` (default `/tmp/scoot-ablation-docs-pass`).
