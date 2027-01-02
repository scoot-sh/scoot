# CI shape (why the splits exist)

`ci.yml` gates every PR by path (the `changes` job); a docs-only push runs
nothing. The main-only workflows skip docs-only pushes too:
`release-pr.yml` ignores `docs/**` and `dev/**`, and `docs-site-deploy.yml`
runs only on `site/**`, its Nix files, what the lab is made of and itself. The jobs run side by side, so
a run costs the longest job, not the sum. `ci-ok` waits for all of them and is
the one required check.

| Job | Runs for | Does |
|---|---|---|
| `changes`, `repo-rules` | everything | which jobs a change needs; that this filter is right, the repository's rules, the tests of its scripts, and the title |
| `blood` | `src/` and what its tests read | `blood check` and the tests, from nothing, in two halves: on a pull request those that bloodtest picks (below), on arm64; else every one, on x86-64 too |
| `blood-tools` | `blood-test`, `blood-build` and what they build with; in the queue any change of the programs | the tests of these two |
| `blood-packages` | what the packages are made of; in the queue any change of the programs | the packages, with the smoke test, the site's flags and keys, hostile clients, and a login and the lock screen in NixOS machines, in jobs beside each other |
| `blood-distro` | `packaging/`, the Nix files and scripts of these packages | the `.deb`, `.rpm` and Arch packages on those systems |
| `nix-check` | `nix/`, `flake.*` and what the modules read; in the queue any change of the programs | `nix fmt`, `nix flake check` |
| `nix-show` | the same | `nix flake show --all-systems` |
| `scootgreet-nixos` | the modules it installs; in the queue any change of the programs | the login screen in seven NixOS machines, in four tests beside each other |
| `lab`, `lab-gl`, `docs-site`, `session-and-promo` | their folders and what they read outside them | their tests and builds |

[`docs/PACKAGE.md`](../docs/PACKAGE.md), "CI", has what the jobs of the programs
cost and what may be cached. `blood-nightly.yml` runs what takes hours, two of
its jobs once a week (`scripts/night-jobs`).

- **One job runs on a Mac, and nothing waits for it:** `mac.yml` tries `scoot-mac` on a
  real screen, only where that folder or its build changes. GitHub's Macs may take ten
  minutes to come. Its rules are in `scoot-tiler`, tested on Linux. `docs/PACKAGE.md`, "On a
  Mac", has what Linux jobs prove of the client there; the Darwin flake checks
  are local-only.
- **A pull request that changes a program** runs its tests and the lab, whose
  fidelity tests read the same sources. The rest meets it in the queue, before it
  is on main: a push may not take longer than its author waits.
- **A pull request tests Blood on arm64 only.** The tests are the same on both, and of
  197 attempts in December 2026 none was red on x86-64 alone. The queue runs
  both, so what only x86-64 finds is found before main, by a return from the queue.
- **A pull request runs the tests of Blood that it can reach** (Steve, 2027-01-01). The queue and the
  night run every one on both processors, so what was passed over is found before main as well.
- **Under five minutes**, from the push to `ci-ok`, is what a run is held to when runners are free: about 15 s go to
  `changes` and 10 to `ci-ok`, so a job has 270 s, 17 of which it sets itself up. What would take longer
  is split, or runs beside something else in its job. The other limit is the 20 runners that all runs of the
  organization share: a full run in the queue takes about that many at once, so two full runs wait for each other,
  and one that changes the packaging too has 21 jobs. Which one waits is chance, so two short ones, `repo-rules` and
  `docs-site`, start after a third, `session-and-promo`, where it runs: 19 want a runner at first, and never more than 20.
- **No push to main runs `ci.yml`:** main becomes the very commit that the queue tested.
- **The nightly and a run by hand** run everything, but for `blood-distro` and the arm64
  jobs of `blood-packages` at night: `blood-nightly.yml` does more of the same; `gh workflow run ci.yml --ref BRANCH -f only=blood`
  runs the jobs of the programs alone.

## Compiled once in a run

Compiling the ten programs takes four cores over three minutes, and `nix-check` and the jobs of the packages need them all. No
cache may have them before main does. So those jobs compile a share each and swap: `.github/actions/programs`
around `scripts/ci-programs`.

- Under Nix each program is a derivation of its own. A job asks which of them no cache has, asks GitHub which of its
  peers run, and deals the programs out by how long each takes; all come to the same answer by themselves. One that dealt otherwise costs time: from each share is taken what is there and still lacking.
- It compiles its share, uploads it as an artifact of the run, and fetches the others'. Meanwhile it builds what
  it needs that hangs on no program (`beside`).
- **No answer hangs on a swap.** What does not come, as its job is red, late (150 s) or still waits for a runner, is compiled by
  whoever needs it. Then the job takes three minutes longer, with a notice that says why.
- What comes is taken by the path that Nix expects of that program, unsigned, from this run, which is one commit: its jobs trust each other.
  Nothing is kept for another run, and nothing gets into the public cache.
- The peers are x86-64 `nix-show` (which only helps), `nix-check`, `packages` and `machines`; arm64 `packages` and `clients`; and for the programs
  of the `.deb`, `.rpm` and Arch packages, on each processor, `upgrade` and `systems`. The greeter's job and the lab compile the two
  programs that they start.

## What is only seen at night

Two things can land and be found red up to a day later. Both were weighed against
25 hours of runs (2026-12-29), in which `ci.yml` took about 4,240 machine-minutes.

- **A job that the filter was wrong to skip.** The queue skips what the change cannot
  reach, and pushes to main used to run it all the same: 1,400 minutes, of
  which 1,000 repeated what had passed in the queue on the same commit. That found a real break twice in
  December 2026. Now the nightly run finds it.
- **A change of the programs that only the Debian, Fedora and Arch packages feel**, 460
  minutes: a C function newer than Debian 12 has, a library that they do not name as
  needed, a file that they do not carry. The Nix packages have newer libraries and show none of
  these. In 60 failed runs since 2026-12-20 that job was red once, on a branch about packaging, which still
  runs it. `blood-nightly.yml` runs it on every system, and `release.yml`
  builds and tests the same before it publishes anything.

An old list in `src/order` (`docs/PACKAGE.md`, "The order of functions") is seen where the packages are built.
The queue warns, and refuses one that is far too old; the night is red already for the warning.
A pull request builds them only when it changes what they are made of. A step that told the others took 164 s
each time and never warned the 23 times it ran, in the day after the lists were traced anew; the queue refused none in 34.

## The filter

`repo-rules` runs `scripts/check-ci-filters.py` and its tests, so the filter
cannot rot. Not `changes` itself: every job waits for that one. It fails when a
file runs fewer jobs than read it:

- what `flake.nix` and `nix/` name by a path literal needs `nix-check`, or for
  the packages (`nix/blood*.nix`) `blood-packages`;
- what a string in `src/`'s sources and tests names outside `src/` needs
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
`.claude/`, run nothing beyond `repo-rules`, the only job that
reads them (`ScriptsReadByNoJobTest`).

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

`concurrency.cancel-in-progress` never applies on main, and
the nightly has its own group so a run by hand cannot displace it. Caches save
only at night and in a run by hand on main: after a new compiler or lock file, runs until
then download Blood's packages again. `nix-build.yml` builds the
packages on main for the public cache, not per-PR CI. The Nix jobs only pull
from that cache: no token, so nothing a pull request builds gets in. The greeter
and lab jobs build only the programs they run (`scoot-alone` in `flake.nix`),
and `nix-build.yml` puts those there too, and what the desktop modules change of nixpkgs (`nix/desktop-packages.nix`).

`repo-rules` runs on every change. Each of its steps runs also when one before
it failed. It checks the title (`scripts/check-pr-title`) on every PR run and in
the merge queue.
GitHub squashes a one-commit PR under its commit's subject instead of the
PR title, so on such a PR the job checks that subject too. A PR edit starts
no run, so a retitle after the last push is caught in the
queue, where the job checks the queued squash commit's own subject. The
same job fails on a skip-CI instruction in the PR's title, body or commits
(`scripts/check-repo-rules --skip-ci-text`): a squash would carry it to
main, and GitHub would skip CI there.

`promo.yml` runs only by hand: it shoots the promo set in a NixOS VM
([promo-shots.md](promo-shots.md#on-nixos)) and keeps it as an artifact.
`nix-check` evaluates that VM and `session-and-promo` tests its scripts.

## What bloodtest picks

On a pull request each half of `blood` asks [bloodtest](https://github.com/steveyackey/bloodtest)
which packages' tests the change can reach (`scripts/bloodtest-picks ask`, two seconds once it is fetched), and
`scripts/blood-test --without` leaves out the others. The run's summary says what was picked, and why.

- **All of it still compiles:** `blood check` takes the whole of `src/` and `bench/`, whatever was picked.
- **When in doubt, every test:** if bloodtest fails, takes over three minutes or gives an answer that makes no sense, and
  for a package that it does not know. Also when something changed that decides which tests run, or
  how: this workflow, the compiler, a lock file, `blood-test` or `bloodtest.rules` (`EVERYTHING` in
  the script). And a package of which a file changed is never left out, whatever bloodtest says.
- **Who runs the rest:** the merge queue and the night (`ci.yml`'s own schedule, not only
  `blood-nightly.yml`), always every test on both processors. To have that before the queue:
  `gh workflow run ci.yml --ref BRANCH -f only=blood`.
- **When the queue finds a failure,** it asks bloodtest too, and says in the summary which packages
  **failed, but were not picked**. That is a bug of bloodtest or a gap in `bloodtest.rules`, and a
  warning on the run. "Cannot be told" is no pass: the log named no package, or one that bloodtest does not know.
  A group in the queue can hold several pull requests, each of which was asked about alone.
- **Is it right?** `bench/bloodtest-plants.py` plants every bug of `bench/planted` and asks whether
  the test that notices it is picked (`docs/TESTS.md` has when it last did, and what it said). Run it after a
  new bloodtest and after an edit of `bloodtest.rules`.
- **Not asked about:** `scripts/test_update_blood.py`, which is no package and always runs.
- **Nothing is kept between runs** but downloads. bloodtest itself comes from the public cache, where
  `nix-build.yml` puts it; a pull request that moves it builds it, in half a minute.
