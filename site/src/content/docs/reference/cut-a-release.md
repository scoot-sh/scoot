---
title: Cut a release
description: "Maintainer task: merge the release PR, dry-run, and recover the tag-triggered release workflow."
---

A release is one tag, `vX.Y.Z`, that releases every binary at the
repository's one version. You choose the version in a release pull request
and merge it. release-plz then creates the tag and starts the
[release workflow](https://github.com/scoot-sh/scoot/blob/main/.github/workflows/release.yml),
which builds and publishes everything. The [versions](./versions.md) page
and `docs/versioning.md` say what a version means and how bumps are
proposed.

## Set up once: let workflows open the release PR

release-plz runs on the workflow's own `GITHUB_TOKEN`; there is no token or
secret to create. It needs one repository setting, off by default:
**Settings > Actions > General > Workflow permissions > Allow GitHub
Actions to create and approve pull requests.** From a terminal (an admin's
`gh`):

```sh
gh api -X PUT repos/scoot-sh/scoot/actions/permissions/workflow \
  -f default_workflow_permissions=read -F can_approve_pull_request_reviews=true
```

While it is off, the "Open or update the release PR" job fails with
"not permitted to create or approve pull requests". Tagging a merged
release PR does not need it.

## Blood or Rust

[`packaging/release-programs`](https://github.com/scoot-sh/scoot/blob/main/packaging/release-programs)
holds one word, `blood` or `rust`: whose programs a release ships. The
workflow reads it at the tagged commit. The names of the files are the same
either way, so the install script and links keep working.

**To go back to Rust** after a bad release:

1. Rehearse it, from `main` as it is. Nothing is published:

   ```sh
   gh workflow run release.yml --ref main -f rehearse=true -f programs=rust
   ```

2. Change the word to `rust` in a pull request and merge it.
3. Release the next patch version ([below](#every-release), or [by
   hand](#tag-a-release-by-hand)). Never reuse the bad version: the install
   script and package managers offer only a higher one.

Until that is out, make the bad release a draft again. The install script
then takes the one before it:

```sh
gh release edit vX.Y.Z --draft
```

## Every release

On every push to main, release-plz keeps one PR open titled
`chore: release vX.Y.Z`. It bumps `[workspace.package] version` and writes
the version's section in `CHANGELOG.md`: a list generated from the commits
since the last tag, grouped by component, above the hand notes written
under Unreleased.

1. Read the PR. Below 1.0 a breaking change bumps the minor and anything
   else the patch. To release a different version, edit `version` under
   `[workspace.package]` in `Cargo.toml` and the heading in `CHANGELOG.md`
   on the PR branch, then run `scripts/sync-packaging-versions` there.
2. Check the two sync commits release-plz pushed: the fuzz lockfiles, then
   the distro packaging (`pkgver` in the five Arch PKGBUILDs with their
   `.SRCINFO`, `Version` plus a `%changelog` entry in the five RPM specs;
   the debs read the workspace version at build time). If one is missing
   or wrong, run the script by hand on the PR branch.
3. Tidy the changelog section if needed. release-plz reads only commits
   that touch `crates/`: it opens no PR for a change to `blood/` alone and
   lists none, so write those under Unreleased yourself, and [tag by
   hand](#tag-a-release-by-hand) when there is nothing else.
4. Approve the PR's held `pull_request` runs ("Approve workflows to run"
   on the PR). This is when CI first runs on the release PR: release-plz
   dispatches nothing, because the branch moves on every push to main.
   Until `ci-ok` finishes green the PR cannot enter the merge queue; it
   is the one required check, so read the packaging and release lint
   results too before merging. The
   builds of the Rust packages (`deb.yml`, `rpm.yml`, `arch.yml`) don't
   run on their own; a release of Blood needs none of them.
5. Check that the last night run is green
   (`gh run list --workflow blood-nightly.yml`), and [rehearse](#rehearse-a-release)
   the release on the PR's `release-plz-…` branch.
6. Merge. release-plz pushes `vX.Y.Z` and dispatches the release workflow.

## Tag a release by hand

If release-plz made no tag for a merged release, tag it yourself. The
version's `## [X.Y.Z] - YYYY-MM-DD` heading must already be in
`CHANGELOG.md` under Unreleased, and the workspace must be at that version:

```sh
git switch main && git pull --ff-only
scripts/workspace-version          # must print X.Y.Z
git tag -a vX.Y.Z -m "scoot vX.Y.Z"
scripts/release-resolve vX.Y.Z --no-github   # the workflow's own gate, locally
git push origin vX.Y.Z
```

`release-resolve` refuses a tag whose version is not the workspace version,
or that is not on main. The push starts the release workflow.

## What the workflow does with the tag

1. Resolve the tag (`scripts/release-resolve`): the `vX.Y.Z` shape, the
   workspace version at the tagged commit, every crate inheriting it, on
   main, `blood` or `rust`. A release that is already complete is a green
   no-op.
2. Stage the vendored tarball, the SBOM and the licenses once.
3. Build `scoot`, `scootbg`, `scootbar`, `scootlaunch`, `scootnotify` and
   `scoot-globalshortcuts-portal` as portable glibc binaries for
   `x86_64-linux` and `aarch64-linux` (glibc floor 2.36), and check that
   every binary starts on a bare Debian 12. In Blood, Nix builds them and
   the `.deb`, `.rpm` and `.pkg.tar.zst` packages, which are then put over
   the Rust ones, used and removed in clean containers; the packages stay
   with the run and are not published. In Rust, `cargo --locked --offline`
   builds them in a Debian 12 container.
4. Assemble the files and `SHA256SUMS`, and take the version's
   `CHANGELOG.md` section as the release notes (`scripts/release-notes`).
5. Verify them before anything is public: run each binary on bare Ubuntu and
   Debian containers, and install and remove the release there with
   `install.sh`.
6. Publish: attest every file with keyless build provenance, upload into a
   draft, compare what GitHub gives back and its attestations, and only then
   publish the draft.

Verify a download yourself with the `--signer-workflow` pin on the
[releases](./releases.md) page.

## Rehearse a release

Builds and verifies any branch as if it were released, with no tag, no
release and no attestation. The files it would publish are the run's
`release-files` artifact, kept for seven days:

```sh
gh workflow run release.yml --ref <branch> -f rehearse=true
```

`-f programs=rust` or `-f programs=blood` rehearses those, whatever
`packaging/release-programs` says.

## Dry-run a tag

The same for a tag that exists on main. Dry-run is the default; it creates
no release and no attestation, and verifies the files it built:

```sh
gh workflow run release --ref main -f tag=vX.Y.Z -f dry_run=true
```

`dry_run=false` publishes for real, and only from the tag itself; from a
branch it is refused. This is what release-plz dispatches, and how you
re-cut after deleting a release:

```sh
gh workflow run release --ref vX.Y.Z -f tag=vX.Y.Z -f dry_run=false
```

## Verify an existing release without publishing

Dispatch with `verify_only` against a tag that already has a release. It
runs only resolve and the verify job, from any ref, and publishes nothing.
Use it to re-check an old release after a workflow change:

```sh
gh workflow run release --ref main -f tag=vX.Y.Z -f verify_only=true
```

## When a run fails

> **Symptom:** the workflow went red on a tag push.

Re-run the failed jobs from the run's page. The run resumes an incomplete
release (a draft counts as incomplete) and uploads only what is missing;
a complete release stops green with "Already released". A retry never
duplicates a release.

> **Symptom:** the published release is wrong (bad notes, wrong files)
> and a re-run only says "Already released".

Delete the release and its tag, then re-cut from the same commit:

```sh
TAG=vX.Y.Z
gh release delete "$TAG" --yes
git push origin ":refs/tags/$TAG"
```

Neither command touches local tags; run `git tag -d "$TAG"` if you made one.

> **Symptom:** a release PR merged but no release appeared.

Open the `release-plz` workflow's "Tag a merged release PR" job. If it made
the tag but the dispatch failed, run the `dry_run=false` command above. If
it made no tag, re-run the job or [tag by hand](#tag-a-release-by-hand).
Either way the release runs once.

> **Symptom:** the release PR exists but CI never ran on it.

Its `pull_request` runs wait for "Approve workflows to run", because
`GITHUB_TOKEN` opened it, and release-plz dispatches none. Approve them as
in step 4.

> **Symptom:** every check is green and auto-merge is on, but the release
> PR never enters the merge queue.

The held `pull_request` runs block it. Approve them on the PR, or with
`gh api -X POST repos/scoot-sh/scoot/actions/runs/<id>/approve` for each
run whose conclusion is `action_required`.

## Downstream bumps (try-scoot and scoot-iso)

[try-scoot](https://github.com/scoot-sh/try-scoot) and
[scoot-iso](https://github.com/scoot-sh/scoot-iso) pin scoot by release
tag. After a release is published, run each repo's bump workflow:

```sh
gh workflow run bump-scoot.yml -R scoot-sh/scoot-iso -f tag=vX.Y.Z
gh workflow run bump-scoot.yml -R scoot-sh/try-scoot -f tag=vX.Y.Z
```

Each run uses `scripts/bump-downstream` from that tag, moves the pin (the
flake input and lock; for the ISO also the installer target flake and the
patch-consistency constants), pushes `ci/bump-scoot-<tag>` and opens or
updates one PR. It never merges.

That PR starts no `pull_request` run, so the workflow dispatches `ci.yml`
on the branch. `gh pr checks` does not list those checks; read them with
`gh api repos/scoot-sh/<repo>/commits/<head-sha>/check-runs`. Review the
lock diff and merge once they are green.

## Pins to bump over time

Release creation and provenance need no signing key and no environment
approval. For Blood, a human bumps the compiler (`scripts/update-blood`) and
the Debian 12 files that set the glibc floor
(`nix/blood-portable-cc.nix`). For Rust, the distro base
(`debian:bookworm-slim`) and the toolchain in
`.github/workflows/release.yml`, which must stay new enough to compile the
tree. The workflow asserts the floor on every run.
