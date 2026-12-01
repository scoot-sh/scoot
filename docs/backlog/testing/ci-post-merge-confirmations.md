---
title: "Confirm #1018 and #1066 on main: nightly cargo test, release-plz install, docs-only pushes"
status: "open"
area: "testing"
priority: "medium"
blocked: null
---

# Confirm #1018 and #1066 on main: nightly cargo test, release-plz install, docs-only pushes

Filed 2026-12-01 by the session that merged both. Serves **daily-drive**: a
broken release or a silently skipped test pass would only show up later.

## Done

- #1018: `cargo test` runs on pushes to main, nightly at 04:23 UTC and on
  dispatch, not on PRs. Its first push run on main (46561329767) was green,
  and the xwayland job ran the one-process pass (`test result: ok. 3155
  passed`).
- #1066: release-plz.yml installs release-plz 0.3.172 with a pinned
  taiki-e/install-action (retries, sha256) instead of the action's
  cargo-binstall download, which failed with HTTP 618. release-plz ignores
  `docs/**` and `dev/**` pushes, and the docs deploy no longer triggers on
  `docs/**`. Merge commit `fa3fb240`. Its runs (release-plz 46583298758,
  docs deploy 46583298659, CI 46583298649) were still running when this was
  filed.

## What to check

1. Run 46583298758: both jobs show "Install release-plz" (taiki-e), the
   `release-plz release` and `release-pr` steps succeed, and the release PR
   (#997) still updates.
2. The next push that touches only `docs/backlog/` or `dev/` starts neither
   release-plz nor the docs deploy (`gh api
   "repos/scoot-sh/scoot/actions/runs?head_sha=<sha>"`).
3. The first scheduled CI run (event `schedule`, after 04:23 UTC on
   2026-12-02) runs the `cargo test` pass, saves no caches and uses the
   `-nightly` concurrency group.

Resolve once all three hold. If one fails, fix it in a new PR. The original
branches were `ci/cargo-test-off-pr-path` and `ci/release-plz-binstall-paths`
(both merged).

## Not in this ticket

The remaining CI speed-ups: `testing/ci-wall-clock-followups`.
