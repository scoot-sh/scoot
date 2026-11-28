---
title: "Looks: follow-ups to shipping the eight and retiring the five"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# Looks: follow-ups to shipping the eight and retiring the five

Filed 2026-11-28 with the PR that shipped hearth, linen, nocturne,
afterglow, sumi, frostline, graphite and matte-ink and retired the five
looks before them. Serves **daily-drive**: what users see first.

## The gap

- **Feature screenshots still show the retired looks.** `full-look.png`
  (desktop index), `launcher-music-desk.png`, `launcher-moonrise.png`,
  `scootlaunch-moonrise.png`, `scootlaunch-music-desk.png`,
  `clipboard-picker.png`, `idle-lock-screen.png`, `screencast-chooser.png`
  and `audio-osd-fullscreen.png` were taken under the old looks. Their
  captions no longer name a look, and NOTICE still covers the third-party
  wallpapers they may show. `scripts/full-look-shot.sh` now needs the
  retired ginger-night example from v0.7.24.
- **The lab's fidelity gate is behind scoot.** Tabular digits (#995), the
  `[state]` ladder and alpha hairlines (#996) and anti-aliased, continuous
  corners (#998) are native now, but `lab/src/fidelity.ts` still tags
  `tabular-nums`, `hairline`, `top-highlight`, `alpha-states`,
  `aa-window-corners` and `continuous-corners` as gaps, so the shipped
  looks carry them only as `# lab.*` comments. Promoting them means
  `[state]` tables in the looks (the lab does not model `[state]` yet) and
  `corner_profile = "continuous"` in the example `scoot.toml` files
  (`appearance.corner_profile` is not an `[apps.scoot]` key).
- **Launcher selected-row contrast.** The flagships mark the launcher's
  selected row with a quiet fill 1.12 to 1.4:1 off the panel (the row
  text clears 4.5:1, the match chip 3:1). The scootlaunch pin was 3:1 for
  the fill; it is now 1.1. Decide whether that is the bar, or retune.
- **Inactive ring contrast.** Every shipped look keeps `border/background`
  at 1.24 to 1.41 (see `look-dark-inactive-ring-contrast.md`, written for
  the old five).
- **`LOOKS_SINCE` in `site/public/install.sh`** assumes the release that
  ships this is v0.8.0. Change it (and the "0.8" in the Theming page) if
  the release is numbered otherwise.

## What to do

Retake the screenshots under the shipped looks (the headless harness in
the PR's report draws the bar, terminals and a notification with real
fonts). Update the fidelity gate and the looks together, with a parity
check. Make the two contrast calls.

## Not in this ticket

The retirement itself and its migration (shipped).
