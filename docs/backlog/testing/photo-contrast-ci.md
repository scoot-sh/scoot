---
title: "Run the photo wallpaper contrast set in CI"
status: "open"
area: "testing"
priority: "low"
blocked: null
---

# Run the photo wallpaper contrast set in CI

Filed 2026-11-30. Serves **daily-drive**: a look change that washes out the bar
over a bright photo should fail a check, not a user's eyes.

## The gap

`lab/scripts/photo-contrast.mjs` measures text contrast on the composited
pixels of the zero-config desktop over six Unsplash photos
(`lab/photos.json`, fetched by `scripts/photo-wallpapers.sh`), but only by
hand: it needs a headless scoot session per look and photo (about 50 s each,
18 runs) and the photos, which are not in the repository. The analytic check
(`contrast/wallpaper.rs`) runs everywhere and covers the worst case; the
measured set catches what the analytic model leaves out (a new surface, a
drawing change).

## What to do

- A CI job on changes to `looks/`, `crates/scootbar`, `crates/scootnotify`,
  `crates/scootlaunch`, `crates/scootui` or `crates/scoot-look`, with the
  photos restored from a cache keyed on `lab/photos.json`'s pins (fetched
  once; the job fails, not skips, on a pin mismatch).
- Run one look per photo class to keep it under ten minutes.

## Not in this ticket

Shipping or committing the photos: they stay test data outside the
repository.
