---
title: "CI: the macOS (scoot client) job is cancelled after ~16-21 min without ever getting a runner"
status: "open"
area: "testing"
priority: "medium"
blocked: null
---

# CI: the macOS (scoot client) job is cancelled after ~16-21 min without ever getting a runner

Filed 2026-12-01. Serves **daily-drive** and **computer use** alike, through
throughput: each cancellation fails `ci-ok`, drops the PR from the merge
queue, and needs a manual re-run or re-queue, which held up a busy merge
train for hours.

## The gap

On 2026-12-01 the `macOS (scoot client)` job (`.github/workflows/ci.yml`,
line 1657; `runs-on: macos-latest`, `timeout-minutes: 30`) was cancelled
repeatedly with no runner assigned (`runner_name` empty, zero steps run).
Its `started_at` equals `created_at`, so the API counts it as started while
it was still queued:

| Run | Event | Attempt | Created (UTC) | Cancelled | Queued for |
|---|---|---|---|---|---|
| 46668780609 | pull_request | 1 | 14:35:21 | 14:54:00 | 18.7 min |
| 46668780609 | pull_request | 2 | 18:07:37 | 18:23:51 | 16.2 min |
| 46682034082 | pull_request (#1046) | 1 | 15:43:22 | 16:00:30 | 17.1 min |
| 46679000608 | merge_group (#1033) | 1 | 15:28:47 | 15:46:50 | 18.1 min |
| 46689529876 | merge_group (#1033) | 1 | 16:26:39 | 16:47:35 | 20.9 min |
| 46714094353 | merge_group (#1046) | 1 | 18:23:22 | 18:39:07 | 15.8 min |

When a runner was assigned, the job took 3-4 min (46668780609 attempt 3:
queued 11.6 min, ran 3.4 min; 46682034082 attempt 2: queued 11.1 min, ran
3.6 min). `ci-wall-clock-followups` already notes macOS queueing of 10+ min
(run 46510554541); this is the step past that, where the wait ends in a
cancellation.

## What to do

Investigate before changing anything (`gh api …/actions/runs/{id}/attempts/{n}/jobs`
gives the timings above):

1. Who cancels it. Neither the job's 30-minute `timeout-minutes` nor the
   workflow's `concurrency` group (`ci.yml` line 106; each merge-group ref is
   its own group) explains a cancel at 16-21 min. Check the merge queue's
   status-check timeout, a newer push or re-queue superseding the run, and
   GitHub's own queued-job limits for `macos-latest`.
2. macOS runner capacity: whether `macos-latest` is short on hosted runners
   at these hours, and whether a pinned image (`macos-15`) or the larger
   runners queue less.
3. Whether queue time counts toward `timeout-minutes` here (the
   `started_at == created_at` shape suggests the API treats it that way).
4. Options once the cause is known: narrow the `macos` path filter (it
   already applies to merge groups, diffed against the queue's base), let
   `ci-ok` treat a never-started macOS job as a retry, or retry it
   automatically once.

## Not in this ticket

The general CI speed-ups (`ci-wall-clock-followups`).
