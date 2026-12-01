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

Checked against main on 2026-12-01 (after #1019).

- **Feature screenshots still show the retired looks.** Nine images,
  each in both `site/src/assets/` and `docs/assets/` where a copy exists,
  were taken before #1001 under the old looks: `full-look.png` (desktop
  index), `launcher-music-desk.png` and `launcher-moonrise.png`
  (`desktop/launcher.md`), `scootlaunch-music-desk.png` and
  `scootlaunch-moonrise.png` (`scootlaunch/panel.md`),
  `clipboard-picker.png`, `idle-lock-screen.png`, `screencast-chooser.png`
  and `audio-osd-fullscreen.png`. Their captions no longer name a look
  (`full-look.png`'s says "a dark look from before 0.8"), and NOTICE
  covers the third-party wallpapers they may show.
  `scripts/full-look-shot.sh` still needs the retired ginger-night example
  from v0.7.24 (`LOOK_SRC`).
- **Other screenshots predate the new desktop too.** `picker-wifi.png` and
  `picker-bluetooth-pair.png` (`desktop/network.md`) show an old
  orange-on-navy look. The five `notifications-*.png` (`desktop/notifications.md`)
  show the plain cards and bar module from before the card, center and
  bar work in #1006 to #1012.
- **The lab's fidelity gate is behind scoot.** Tabular digits (#995),
  the `[state]` ladder and alpha hairlines (#996) and anti-aliased,
  continuous corners (#998) are native, but `lab/src/fidelity.ts` still
  lists `tabular-nums`, `hairline`, `top-highlight`, `alpha-states`,
  `aa-window-corners` and `continuous-corners` in `GAPS`, and
  `NATIVE_EFFECTS` still says "Rounded window corners as a 1 px
  staircase". The shipped looks carry these only as `# lab.*` comments
  (afterglow: `lab.tabular-nums`, `lab.hairline`, `lab.highlight`,
  `lab.state-alpha`, `lab.aa-corners`, `lab.corners`). Promoting them
  means `[state]` tables in the looks (no shipped look has one, and the
  lab does not model `[state]`) and `corner_profile = "continuous"` in the
  example `scoot.toml` files (`appearance.corner_profile` is not a look
  key).
- **Launcher selected-row contrast.** The selected row is a quiet fill
  1.12 to 1.4:1 off the panel plus the app's wash (#1011), which
  `scootlaunch`'s `Look::row_wash` lowers until the row ink still reads at
  4.5:1. The match chip holds 3:1. Decide whether a 1.1:1 fill is the bar,
  or retune.
- **Inactive ring contrast.** `border/background` measures 1.24 to 1.31 on
  the six looks that draw an inactive ring (graphite, hearth, linen,
  matte-ink, nocturne, sumi). afterglow and frostline set
  `ring-inactive-width = 0`. `look-dark-inactive-ring-contrast.md` still
  lists only the retired looks.
- **`LOOKS_SINCE=0.8.0` in `site/public/install.sh`** and "0.8" on the
  Theming page assume the release that ships the eight is v0.8.0 (the
  workspace is still 0.7.24). Change both if it is numbered otherwise.

## What to do

Retake the screenshots above under the shipped looks, and update
`full-look-shot.sh` to a shipped look. Move the six effects from `GAPS` to
`NATIVE_EFFECTS` and update the looks in the same PR, with a parity
check. Make the two contrast calls.

## Not in this ticket

The retirement itself and its migration (shipped).
