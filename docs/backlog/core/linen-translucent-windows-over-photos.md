---
title: "Linen's translucent windows look milky over busy or saturated photos"
status: "open"
area: "core"
priority: "low"
blocked: null
---

# Linen's translucent windows look milky over busy or saturated photos

Filed 2026-11-30. Serves **daily-drive**: the default light look should stay
clean over the photo a user drops in.

## The gap

Linen draws its terminals at `[opacity] terminal = 0.92` (paper `#f7f2ea`).
Over the busy (neon street) and saturated (paint orb) photos of the photo test
set (`lab/photos.json`), the photo ghosts through as a milky, tinted haze
behind the text. Contrast still passes (window foreground worst 11.71:1,
measured by `lab/scripts/photo-contrast.mjs`), so this is a looks problem, not
a legibility one. Shots: `busy-afterglow-linen-fromimage.png` and
`saturated-afterglow-linen-fromimage.png` from PR #1014.

## What to do

Candidate for design-push item 2w (windows on the shared language): decide
the light looks' window translucency together with the window glass and the
surface tokens. Options to compare in the lab over the photo set: opaque paper
windows; a higher alpha; a scrim tint toward the look's background instead of
flat alpha.

## Not in this ticket

Afterglow's dark windows (0.88), which darken a photo rather than wash it out.
