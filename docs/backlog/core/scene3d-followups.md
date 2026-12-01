---
title: "scene3d follow-ups from review: scatter, glass kinds, rain coverage, budget headroom"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# scene3d follow-ups from review: scatter, glass kinds, rain coverage, budget headroom

Filed 2026-12-01. Serves **daily-drive**. Collected from the reviews of #1047 and #1062 (both merged).

## The gap

- **No `scatter` node:** `scene3d` has none yet. It was designed for: a seeded Poisson-disk placement drawn with InstancedMesh.
- **Glass kinds:** `set.window.glass` accepts only `clear`. `fog` and blinds are unbuilt (the blinds are in `scene3d-morning-keys`).
- **Rain coverage:** Night desk's rain rectangle is set as fractions, because the cost model prices an anchored edge as the whole canvas. It misses part of the glass at 3:2, 4:3 and 5:4, and under a left or center composition. The fix is to make cost resolve anchors, then clip the rain to `set:window.tl`/`br`.
- **Budget headroom:** Night desk costs 8.41 of 8.5 and depends on scene3d's prices. The rain price was fit on one loaded box, with no random GL sweep.
- **Composition:** in a left composition, Side B's sleeve and stack run off the left edge. The validator warns, but the camera doesn't re-aim the whole set.
- **Bundle size:** the main lab chunk is over vite's 900 kB warning, on main as well. scene3d adds 20 kB gzipped.
- **Window frame:** set pieces are exempt from the bar-band check, so the window frame can cross the band.
