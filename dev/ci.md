# CI shape (why the splits exist)

`ci.yml` gates every PR by path (the `changes` job); a docs-only push runs
nothing. The main-only workflows skip docs-only pushes too:
`release-pr.yml` ignores `docs/**` and `dev/**`, and `docs-site-deploy.yml`
runs only on `site/**`, its Nix file and itself. The jobs run side by side, so
a run costs the longest job, not the sum. `ci-ok` waits for all of them and is
the one required check.

| Job | Runs for | Does |
|---|---|---|
| `changes`, `ci-filters`, `repo-rules`, `pr-title` | everything | which jobs a change needs; that this filter is right; the repository's rules and the tests of its scripts; the title |
| `blood` | `blood/` and what its tests read | `blood check` and every test, from nothing, on arm64 and x86-64 in two halves each |
| `blood-packages`, `blood-distro` | what the packages are made of; in the queue and on main any change of the programs | the packages, with the smoke test, the site's flags and keys, hostile clients, and a login and the lock screen in NixOS machines; the `.deb`, `.rpm` and Arch packages on those systems |
| `nix-check` | `nix/`, `flake.*` and what the modules read; in the queue any change of the programs | `nix fmt`, `nix flake check`, `nix flake show --all-systems` |
| `scootgreet-nixos` | the modules it installs; in the queue any change of the programs | the login screen in six NixOS machines, in three tests beside each other |
| `lab`, `lab-gl`, `docs-site`, `promo`, `session-harness` | their folders and what they read outside them | their tests and builds |
| `bloodtest-audit` | as `blood`, on a pull request | only informs (below) |

[`blood/PACKAGE.md`](../blood/PACKAGE.md), "CI", has what the jobs of the programs
cost and what may be cached. `blood-nightly.yml` runs what takes hours.

- **No job runs on a Mac:** scoot is a Linux compositor. `blood/PACKAGE.md`, "On a
  Mac", has what Linux jobs prove of the client there; the Darwin flake checks
  are local-only.
- **A pull request that changes a program** runs its tests and the lab, whose
  fidelity tests read the same sources. The rest meets it in the queue, before it
  is on main: a push may not take longer than its author waits.
- **A push to main** runs every job but the three of the programs, and those for
  what the push changed; when that cannot be told, all. A nightly run and a
  dispatch run everything; `gh workflow run ci.yml --ref BRANCH -f only=blood`
  runs the jobs of the programs alone.

## The filter

`ci-filters` runs `scripts/check-ci-filters.py` and its tests, so the filter
cannot rot. Not `changes` itself: every job waits for that one. It fails when a
file runs fewer jobs than read it:

- what `flake.nix` and `nix/` name by a path literal needs `nix-check`, or for
  the packages (`nix/blood*.nix`) `blood-packages`;
- what a string in `blood/`'s sources and tests names outside `blood/` needs
  `blood`;
- every path outside `lab/` that a string in `lab/src`, `lab/tests` or
  `lab/scripts` names relative to its file (an import, a glob,
  `new URL(..., import.meta.url)`, `resolve(__dirname, ...)`) needs `lab`. A
  `${x}` part is filled with each string in the same file when it is the only
  one, and matches one path segment otherwise; a computed path that names no
  file fails the check. A path built some other way (`join(repo, "looks")`) is
  not seen;
- what is read only at run time stands by hand in `HAND_PROBES`.

An unknown path runs everything. CI's own check scripts and their tests, and
`.claude/`, run nothing beyond the jobs that always run, the only ones that
read them (`ScriptsReadByNoJobTest`).

A `ci.yml` edit runs the jobs it changes, not every job:
`scripts/ci-workflow-jobs` compares the file at the base and the head
job by job. Each changed or added job runs, and so does every job that
`needs:` one of them, transitively. So does every job a running job
needs: GitHub skips a job whose dependency didn't run, and `ci-ok`
counts a skip as a pass. Each runs through its own gate output, read
from the head and set after the rules that lower outputs, so other jobs
on the same gate run too. `ci-ok` runs on every event anyway, so an
edit to it alone runs nothing more, and what it needs isn't forced.
Every parse the script can't be sure of runs everything. It reads the
jobs by accepting only the shapes it knows. After `jobs:`, every line
must be one of these:
- blank;
- a comment;
- `  name:` with nothing after the colon;
- `    key:` or `    key: value`, where the value is a scalar that ends
  on its line;
- a deeper line under a key other than `if:`.

Under `needs:`, only `      - name` lines are allowed. Any other line
leaves `ci.yml` to the catch-all. So do these:
- a line outside that grammar: a flow-style job, a top-level key after
  the jobs, an odd indent, a tab, a flow mapping, a block scalar or a
  multi-line string as a job key's value, a `[ ]` list for any key but
  `needs:`, or an `if:` that goes on past its line;
- a quoted job-level `if:`, or a backslash in any job key's value:
  GitHub decodes a double-quoted `\x6e` to `n`, and the script doesn't;
- text outside `jobs:` changed (`on`, `env`, `permissions`,
  `concurrency`, a comment above the first job);
- the `changes` job changed;
- a YAML anchor, alias, merge key, or `!!` or `!<` tag anywhere in either
  version;
- a job that will run (changed, needing a changed job, or needed by a
  running one), `ci-ok` aside, says `needs` in any case outside its
  `needs:` key and its job-level `if:`. Only those two are forced, so a
  step's `if:`, an `env:` or a matrix that reads `needs` could see an
  output the edit didn't set. The check reads the text as written and
  with every double-quoted escape decoded, `run:` scripts included, so
  `\x6e` can't spell `needs`. A comment that says "needs" counts too,
  so ci.yml's job comments avoid the word;
- a `needs:` that isn't one name, a one-line `[a, b]` or a block list of
  names, or that names something that isn't a job;
- a job-level `if:` that says `needs`, in any case, but isn't the
  forceable shape: `${{ !cancelled() && T }}`, where T is one positive
  `needs.changes.outputs.X != 'false'` test, a bracketed `||` of them, or
  an `&&` chain of them. An `if:` that names an output the `changes` job
  lacks counts too. An `if:` with no `needs` in it is fine;
- a job that a running job needs has an `if:` it can't force, such as an
  event test;
- `ci.yml` at either commit is missing or has no `jobs:`.

A test feeds the real `ci.yml` through the grammar, so the grammar
can't drift from the file.

The threat model, which is what a review checks: the script trusts two
things. First, the grammar finds each job, its `needs:` and its
job-level `if:` exactly as GitHub reads them. Second, those two are a
running job's only reads of any other job: no other `needs`, in any
case or behind any escape, and nothing outside the jobs or in the
`changes` job changed. Anything it can't show both hold for runs
everything.

A `ci.yml` change plus other files runs the union.
`WorkflowJobsTest` in `scripts/test_check_ci_filters.py` runs the
classify step on planted edits for each rule.

What only the flake check reads (`nix/tests.nix`, the other `nix/*-tests.nix`,
`nix/scootui-nixos-fonts-check.nix`, `nix/modules/`, the test looks and look
packs) runs only `nix-check`. `flake.nix` names these files only in its
`checks`, `homeModules` and `nixosModules` outputs; every other job's Nix never
evaluates those, and `NixFlakeOnlyTest` fails if that changes.

## What runs when it is not a pull request

`concurrency.cancel-in-progress` applies to PR pushes only, never main, and
the nightly has its own group so it cannot displace a push run. Caches save
only on pushes to main and dispatches on main. `nix-build.yml` builds the
packages on main for the public cache, not per-PR CI. The Nix jobs only pull
from that cache: no token, so nothing a pull request builds gets in. The greeter
and lab jobs build only the programs they run (`scoot-alone` in `flake.nix`),
and `nix-build.yml` puts those there too.

The `pr-title` job (`scripts/check-pr-title`) runs on every PR run and in
the merge queue, ungated like repo-rules because it is seconds of Python.
GitHub squashes a one-commit PR under its commit's subject instead of the
PR title, so on such a PR the job checks that subject too. A PR edit starts
no run, so a retitle after the last push is caught in the
queue, where the job checks the queued squash commit's own subject. The
same job fails on a skip-CI instruction in the PR's title, body or commits
(`scripts/check-repo-rules --skip-ci-text`): a squash would carry it to
main, and GitHub would skip CI there.

`promo.yml` runs only by hand: it shoots the promo set in a NixOS VM
([promo-shots.md](promo-shots.md#on-nixos)) and keeps it as an artifact.
`nix-check` evaluates that VM and the `promo` job tests its scripts.

## bloodtest's audit

[bloodtest](https://github.com/steveyackey/bloodtest) runs only the tests that a
change can reach. Before it may choose for CI, the "bloodtest audit (Blood)" job
watches it: it runs all of Blood's tests, from nothing, and says which of those that
failed bloodtest would have passed over (`scripts/bloodtest-audit`). It stops nobody:
it is not in `ci-ok`, and it may fail.

- **Its last step is another matter:** on a pull request it builds the programs and warns
  when a list in `blood/order` is on its way to being too old (`blood/PACKAGE.md`, "The order of functions").
- **When:** when `blood/` or what builds it changes, on a pull request against its
  base, and by hand (`gh workflow run ci.yml --ref BRANCH -f only=blood`) against
  `origin/main`. In the queue, on main and at night it starts and does nothing.
- **What it says:** a table in the run's summary: how many were picked, run and
  failed, how many **failed, but were not picked**, and the seconds that the picked
  ones alone took. The artifact `bloodtest-audit` has the same as JSON, and the log.
- **How to read it:** red means that a failure was not picked, or that bloodtest could
  not work. A green run in which nothing failed proves nothing; one in which
  everything was picked neither.
  The stronger proof is `blood/bench/bloodtest-plants.py`: it plants every bug of
  `blood/bench/planted` and asks whether the test that notices it is picked.
- **Nothing is kept between runs** but downloads, as in the `blood` job.
