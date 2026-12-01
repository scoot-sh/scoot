---
title: "Chrome fade and wallpaper transition start on one clock"
status: "open"
area: "core"
priority: "low"
blocked: null
---

# Chrome fade and wallpaper transition start on one clock

Filed 2026-12-01. Serves **daily-drive**. Found in the review of PR #1053 (`feat/chrome-crossfade`): non-blocking finding 5.

## The gap

On a look apply, the window ring and the bar start cross-fading as soon as scoot reloads the look. scootbg starts the wallpaper transition only after `apply-config` has spawned and the new image is decoded. Both use the same duration and curve, but they don't start together. In a debug build the wallpaper kept moving about 2 s after the chrome had landed. Release builds are much closer but still not in sync. The lab keeps this as the `chrome-fade-lead` entry in `LAB_APPROXIMATIONS`.

## What to do

- Start the chrome fade when scootbg's first transition frame commits, not at the reload. Either:
  - scoot watches for the wallpaper surface's first new buffer after the hand-over, or
  - scootbg reports its start time (`apply-config`'s reply already waits for the change to reach the screen).
- Fall back to starting at the reload after a short bound, so a slow decode never delays the chrome indefinitely.
- Measure the start skew in a release build before and after the change.
