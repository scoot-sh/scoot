# Versioning: one version for the whole repository

scoot has one version. `[workspace.package] version` in the root
`Cargo.toml` is it, and every crate inherits it with
`version.workspace = true`: the binaries (`scoot`, which carries
`scoot msg`; `scootbg`; `scootbar`; `scootnotify`; `scootlaunch`;
later `scootgreet`) and the libraries (`scootctl`, `scoot-core`, `scoot-ipc`,
`scootbg-mem`). A release is one tag, `vX.Y.Z`, that releases every binary
at that version. There are no per-package versions or tags, and nothing is
published to crates.io (`publish = false` stays where it is).

## What a version means

A version names the **whole suite's public interface**: every binary's CLI
flags, every config-file schema (`[layout]`, `[binds]`, `[wallpaper]`, the
bar's config), the `scoot msg` request/action/event grammar and reply shapes,
and the control protocols below. A change that makes a user or an
integrating agent do something different is a bump for the whole suite,
whichever binary it touched.

Inside one release: **same version**. Install, upgrade
and run every binary at one version. Across versions, compatibility is
carried by protocol numbers, never by crate versions.

## The protocol numbers

Each wire contract between two processes has its own number. A number only
moves when an old peer would misread a new one. Versions say nothing about
compatibility; these numbers do.

| Contract | Constant | Between | Enforced |
|---|---|---|---|
| scoot IPC | `scoot_ipc::PROTOCOL_VERSION` | scoot and any IPC client: `scoot msg` from another build (a Mac client driving a VM), agents, scripts | Advertised, not enforced. `scoot --version` prints it (`scoot 0.2.1 (ipc protocol 18)`) and the `version` reply carries it. A client compares it before relying on newer requests. `scoot msg` itself does not refuse a mismatch yet. |
| scootbg control | `scootbg::protocol::PROTOCOL_VERSION` | scoot (`[wallpaper]` through `scootbg apply-config`) or the `scootbg` CLI, and the scootbg daemon | Yes, both ends. Every request names its protocol and the daemon refuses another one. `apply-config` opens with a `version` request: a different protocol is an error with the fix (`scootbg kill`, then reload), a different version only a warning. |
| scootbar control | `scootbar::control::protocol::PROTOCOL_VERSION` | `scootbar msg` and the scootbar daemon | Yes. A request whose protocol differs is refused. |
| Looks `schema` | not landed yet | the looks a desktop profile reads | To be numbered and checked when it lands. |

scootbar talks to the compositor through standard Wayland protocols. Its only
scoot-specific call is the `{ scoot = "quit" }` action, one fixed IPC line
pinned by a test against `scoot-ipc`.

New request types and fields can stay inside a protocol number when an older
peer answers them safely. For example, an old scootbg answers
`set-workspace` with `unknown request`. Config-schema strictness is what makes
this safe: scootbg refuses unknown section keys (`deny_unknown_fields`), so a
newer scoot sending a key an older scootbg does not know fails loudly (exit 2,
the session keeps its background color) instead of silently dropping it.

The look-scoped reload follows the same rule, with the tag doing the work.
`reload_look` (`scoot msg reload --look`) is a distinct request tag, not a
`scope` field on `reload`: a `scope` field would be unsafe here because
serde's internally-tagged unit variants drain and ignore extra fields, so an
older compositor would decode `{"type":"reload","scope":"look"}` as a plain
reload and apply the pending edits the scope exists to skip. With a distinct
tag an older compositor answers an ordinary unknown-request `error` and keeps
serving -- never a plain reload. The client prints that error and exits
non-zero, with the running config untouched. An additive new request like
this is not breaking, so it does not change `PROTOCOL_VERSION` and the commit carries
no `!` marker. The bar's scoped reload follows the same rule the other way:
`reload-look` is a distinct `type`, not a `scope` field on `reload`, because
an older bar ignores unknown fields and would run a plain reload on the
field form. `scootbar`'s `PROTOCOL_VERSION` stays 1 for the same reason.

## How a version moves

Conventional Commits feed the changelog and propose the bump; the maintainer
decides it in the release PR.

- **Pre-1.0 (today)**: if any commit since the last tag is breaking (`!`
  after the type or scope, or a `BREAKING CHANGE:` footer), the next version
  bumps the minor (`0.2.3` -> `0.3.0`). Otherwise it bumps the patch
  (`0.2.3` -> `0.2.4`), `feat` included.
- **1.0** is the maintainer's call. It comes once the IPC protocol and the
  config schemas have a written support promise. After that the usual SemVer
  rules apply: breaking bumps the major, `feat` the minor, everything else
  the patch.
- "Breaking" means the public interface above: a removed or renamed flag,
  config key or request, a reply field that changes meaning, or a protocol
  bump an older peer cannot speak.
- A commit counts only if it touches a crate under `crates/`. A change only to
  `blood/`, `resources/`, `packaging/`, the flake or the site neither moves the
  version nor appears in the generated changelog, though after v0.9.0 the
  released programs are those in `blood/`. Write a hand note under the
  Unreleased heading in `CHANGELOG.md` when one of those matters to users.

## The release PR

[release-plz](https://release-plz.dev) (`release-plz.toml`,
`.github/workflows/release-plz.yml`) keeps one pull request open on main,
titled `chore: release vX.Y.Z`. It:

1. bumps `[workspace.package] version` (and the workspace entries in
   `Cargo.lock`), then commits `scripts/sync-fuzz-locks` to the branch so the
   fuzz crates' own lockfiles (`crates/*/fuzz/Cargo.lock`, not in the
   workspace) follow;
2. inserts `## [X.Y.Z] - <date>` directly under `## Unreleased` in the root
   `CHANGELOG.md`, with a list generated from the commits since the last tag,
   grouped by scope (component) and labeled by kind. The hand-written notes
   that were under Unreleased now sit inside that version's section.

A new crate under `crates/` needs a `[[package]]` entry in `release-plz.toml`
with its own `git_tag_name` (for example `<crate>-v{{ version }}`) the first
release after it lands. All packages share the `v{{ version }}` tag, so
without it release-plz looks for the crate in the previous release's checkout,
where it does not exist, and the release PR job fails. A crate whose changes
are user-visible also goes in the `scoot` package's `changelog_include`. CI enforces the entry:
`scripts/check-release-plz-crates` fails a change that adds a crate without
one, and warns about an entry whose crate is already in the last tag (drop it
in the next release PR).

The maintainer reviews the PR and may change the version in `Cargo.toml` and
the heading in `CHANGELOG.md` before merging. Merging it is the release:
release-plz creates the `vX.Y.Z` tag and then starts
`.github/workflows/release.yml` on that tag. That workflow checks the tag
(`scripts/release-resolve`), builds every binary, from Blood or from Rust as
`packaging/release-programs` says at that commit, and publishes the one
GitHub Release with the vendored source tarball, portable binaries for both
architectures, their licenses, an SBOM, checksums, provenance, and the version's
`CHANGELOG.md` section as its notes (`scripts/release-notes`). Before
anything is public, the same workflow's verify job proves the files
(checksums, every binary runs on bare Ubuntu and Debian containers,
`install.sh` installs and removes them). They are then attested and put in a
draft, which is published once GitHub gives back the same files.

**No secret is involved.** release-plz runs on the workflow's own
`GITHUB_TOKEN`, and GitHub starts no workflow for an event that token
causes, except `workflow_dispatch` and `repository_dispatch`
([Triggering a workflow from a
workflow](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/trigger-a-workflow#triggering-a-workflow-from-a-workflow)).
So `release-plz.yml` dispatches the release itself, and leaves the release
PR's checks to the maintainer:

- After creating the tag, `release.yml` on it (`--ref vX.Y.Z`,
  `dry_run=false`).
- After opening or updating the release PR, it commits
  `scripts/sync-fuzz-locks` and `scripts/sync-packaging-versions` onto the
  PR's branch (both idempotent; the debs need no sync because
  `packaging/deb/deb-meta.py` reads the workspace version at build time),
  and dispatches nothing. The branch moves on every push to main, and a
  dispatched run never satisfied the merge queue anyway, so CI runs only
  when you're ready to release.
- The PR's own `pull_request` runs (`ci.yml`, `packaging.yml` and
  `release.yml`'s lint job) are held until a maintainer approves them, and
  the merge queue won't take the PR until `ci-ok` passes (the one required
  check; read the other two before merging). Then the queue runs
  CI once more before merging. Approve them on the PR or with
  `gh api -X POST repos/<owner>/<repo>/actions/runs/<id>/approve`.
- The builds of the Rust packages (`deb.yml`, `rpm.yml`, `arch.yml`) run
  only by hand. Blood's packages are built and tried in the release run
  itself; nothing publishes either yet.

One repository setting lets `GITHUB_TOKEN` open the PR: Settings > Actions
> General > Workflow permissions > "Allow GitHub Actions to create and
approve pull requests". Nothing here approves a PR, and main has no
required reviews.

A maintainer can still push a `v*` tag by hand. Both paths share one
concurrency group per tag, and `release-resolve --complete-ok` turns an
already-complete release into a green no-op, so a tag releases once. A
dispatch that would publish must run on the tag itself; from a branch only
a dry run is allowed. Run the Arch, Debian and RPM workflows by hand before
going back to packages of the programs in Rust. The steps are on
the site's [cut a release](https://www.scoot.sh/reference/cut-a-release/)
page.

## What a build that is not a release calls itself

A build of any commit other than a release tag labels its version with
SemVer build metadata: `<last tag>+<commits since it>.g<commit>`.

```console
$ scoot --version
scoot 0.2.1+14.g615608c (ipc protocol 13)
```

The line keeps its shape (`scoot X (ipc protocol N)`); only `X` grows the
suffix, and the IPC `version` reply carries the same string. The
`scoot-version` crate's build script works it out from `git describe`
(`crates/scoot-version/build_label.rs`), and `scoot`, `scootbg` and
`scootbar` print its `VERSION`:

- At a `vX.Y.Z` tag, or from a tree with no `.git` (the release tarball, a
  Nix build), the plain version: `0.2.1`.
- A tree unpacked inside some other repository (an AUR clone) gets the plain
  version, never that repository's history.
- Uncommitted changes are not marked. Cargo cannot cheaply tell a build
  script that the work tree changed, so a `.dirty` suffix would go stale.

Nix builds deliberately print the plain version. Putting `self.rev` into a
derivation would change it on every commit, so every merge (docs-only ones
included) would rebuild every package, and a `github:` user at a docs-only
commit would miss Cachix and build locally. FlakeHub's version already names
the commit (below).

Packages built from main use the same numbers in their own spelling:

| Where | Spelling |
|---|---|
| `--version` (cargo builds from a checkout, `-git` packages) | `0.2.1+14.g615608c` |
| Arch `-git` `pkgver` | `0.2.1.r14.g615608c` |
| FlakeHub rolling release | `0.3.<commits on main>+rev-<commit>` |

## FlakeHub's rolling numbers

Every push to main publishes the flake to FlakeHub as a rolling release
numbered `<major>.<minor + 1>.<commits on main>`, from the workspace version
(`scripts/workspace-version --rolling`, passed as `rolling-major` and
`rolling-minor` in `.github/workflows/nix-build.yml`). While the workspace reads 0.2.x, main publishes
`0.3.<count>`. That sorts above every `v0.2.x` tag and above the `0.1.<count>`
releases published before this scheme (the reason the first tag was
v0.2.0), so a FlakeHub constraint never prefers
an older main.

## The tools

```sh
scripts/workspace-version            # 0.2.1
scripts/workspace-version --rolling  # 0.3, the FlakeHub rolling prefix
scripts/workspace-version --check    # fails if a crate sets its own version
scripts/release-resolve v0.2.1 --no-github   # the release gate, run locally
scripts/release-resolve --rehearse   # the plan for the commit checked out
scripts/release-notes 0.2.1          # that version's CHANGELOG.md section
scripts/blood-sbom                   # what is compiled into Blood's programs
```

All are stdlib Python with tests in `scripts/test_release_resolve.py` and
`scripts/test_blood_sbom.py`, which `release.yml`'s lint job runs on every pull request that touches the release
tooling.
