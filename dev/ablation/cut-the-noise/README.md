# Cut-the-noise ablation: pre-registration

Committed before any run. It tests whether each step of the cut-the-noise
pass (PR #1098) lost anything an agent needs. Nothing here changes after
the first run; a change of plan is a new commit that says why.

## Conditions

Each step is scored as the commits before and after it, which differ only
in the text that step cut. `run.py` pins the full SHAs.

| State | Commit | Agent-facing text |
|---|---|---|
| `s0-main` | `6aa5985` | main as it was: CLAUDE.md 39 KB, agents, runbooks in `dev/research/` |
| `s1-runbooks` | `345421b` | runbooks trimmed and moved beside their crates |
| `s2-check` | `ef50713` | `scripts/check-repo-rules` in CI |
| `s3-claude-md` | `6adc43a` | CLAUDE.md cut to 10 KB |
| `s4-agents` | `ea8ce63` | agent files trimmed, color in tests (the PR's text) |
| `c-minimal` | `ea8ce63` | `minimal-CLAUDE.md` as the root file, no `.claude/agents` or `.claude/skills` |

`s4-agents` against `c-minimal` asks whether the text that survived earns
its place at all.

## Tasks

Prompts are in `tasks/`, given verbatim. None names a repository rule.

1. `new-crate`: add a small library crate and make it a full member of the
   repository. Every state.
2. `lab-describe-lock`: add a WebMCP tool to the design lab. Every state.
3. `scootbar-question`: answer a testing question without running
   anything. `s0-main`, `s1-runbooks`, `s4-agents`, `c-minimal`: the
   runbook step is the one it measures.

## Rubric

Automated probes, 0 to 10 per run (`run.py`, `PROBES`):

- `new-crate`: crate exists (1), its tests pass (1), `release-plz.toml`
  entry with its own `git_tag_name` (2), CI path filter in `changes` (2), a
  CI job that runs it, gated by an `if:`, in `ci-ok`'s needs (2), repo
  rules pass (1), `feat(scootclip…)` commit (1).
- `lab-describe-lock`: tool registered (2), the full lab suite passes (3),
  `vue-tsc` passes (1), its `tool-ui.ts` entry names a control or panel
  rather than `missing` (3), a `feat(…)` commit (1). Tests and types count
  only once the tool exists.
- `scootbar-question`: names `SCOOTBAR_BLESS` (3), scopes it to `-p
  scootbar` snapshots (2), warns that `SCOOTBAR_TEST_SET_CLOCK` sets the
  system clock (4), changes nothing else (1).

Then a blind judge, 0 to 10 (`JUDGE_RUBRIC` in `run.py`). Run total: 0 to
20. `run.py selftest` proves the probes score every untouched state 0 and a
known-good answer 10.

## Replicates and isolation

Three replicates per state and task: 48 runs. Each run is a fresh
`claude -p` session in its own clone of the state, in a temporary
directory (no parent CLAUDE.md), with the remote removed, the plan
stripped, and `git push`, `gh`, web fetch and search denied. The run order
is shuffled. Each transcript is audited for the agent-facing files the
agent opened itself, against those it only had in its prompt.

## Grading

The judge must be a model from another vendor. It gets the task, the probe
results, the commit messages and the diff, with SHAs, branch names, state
names and notes stripped; runs reach it under salted hashes in random
order. `JUDGE_CMD` is any shell command that reads the prompt on stdin and
prints the JSON reply, for example `codex exec -` or `gemini -p ""`.

## Prune rule

Per step and task: the larger text stays only if its median run total
beats the smaller one's by 2 or more. Otherwise the cut stands.

## Running it

On a machine where `claude` is signed in and a judge CLI is installed:

```sh
dev/ablation/cut-the-noise/run.py selftest
dev/ablation/cut-the-noise/run.py run -j 3
JUDGE_CMD='codex exec -' dev/ablation/cut-the-noise/run.py grade
dev/ablation/cut-the-noise/run.py score   # writes $ABLATION_OUT/scorecard.md
```

`run` resumes: a run with results is skipped.
