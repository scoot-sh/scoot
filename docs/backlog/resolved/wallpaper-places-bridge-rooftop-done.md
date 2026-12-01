---
title: "Finish the bridge (#1037) and rooftop (#1064) wallpaper layers: rebase, delta review, merge"
status: "resolved"
area: "resolved"
priority: null
blocked: null
resolved: "2026-12-01"
---

# Finish the bridge (#1037) and rooftop (#1064) wallpaper layers: rebase, delta review, merge

Filed 2026-12-01. Serves **daily-drive**: both layers frame the city wallpaper (`skyline`), and the default is the product.

## Done

- **`bridge`**: PR #1037, branch `claude/places-bridge-aen6ju`, head `298ab664`. Suspension, arch and viaduct kinds, deck lamps with one bounded halo, and the shared catenary helper (`places/catenary.ts`). It is a keep-clear boxed subject, and the Harbor bridge library scene ships with it. Independent review is clean after three rounds (verdicts posted on the PR). CI passed on an earlier head.
- **`rooftop`**: PR #1064, branch `claude/places-rooftop-aen6ju`, head `bab02278`, stacked on #1037. A foreground framing layer (parapets, a water tower, vents, AC boxes, string bulbs on the catenary helper), with the Rooftop dusk library scene. Independent review is clean after two rounds (verdicts posted on the PR).

Neither merged before the 2026-12-01 05:45 UTC deadline. Main moved underneath them (#1047 scene3d, #1030 golden hashes, #1054, #1039, #1021 and others), and the CI queue was about 55 runs deep.

## What to do

1. Rebase #1037 onto main. Expect conflicts in `catalog.ts`, `spec.ts`, `raster-fuzz.cjs`, `LOOKS.md`, `README.md`, the schema and the `styles.test.ts` digest guard; keep both sides. Keep every `places/*.ts` file and main's `gl/shapes.ts` in the `__RENDERER__` digest. Get a delta review posted on the PR, wait for green CI, and merge.
2. Rebase #1064 onto main with `git rebase --onto origin/main 298ab664`. Delta review, CI, merge.
3. Then try a bridge in the Nocturne harbor city (once `skyline` is on main). Ship it only if the full default desktop is stronger.

Nits to fold in:
- Bridge: the lab main chunk is past `chunkSizeWarningLimit` (900 kB).
- Bridge, done on #1037: the `towerHeight` help states the real clamp (`max(24, 0.03·H) + 5`); `subjectHalf` resolves `deck` with the renderer's own y resolver (subject mirror and named anchors), so the rendered and keep-clear half-widths agree; `sag` (suspension only), `towerHeight` and `hangers` (suspension and arch) are refused elsewhere through `only`; `SUBJECT_TYPES` lives once, in `catalog.ts`.
- Rooftop: it ignores a stricter `keepClear.margin`, and its keep-clear test proves nothing for an unboxed layer. `SIDE_MIN` is 0.07W, not 0.08W, at reach below 0.16. The ladder rail can stand alone when u < 0.44. It imports helpers from `bridge.ts`; move them to a shared `places/pen.ts`, and drop `KEEP_MARGIN` in favor of the keep-clear default.

## Not in this ticket

`town`, `street` and `diorama` (`wallpaper-places`); `city3d` (`wallpaper-city3d`).

## Resolution (2026-12-01)

- `bridge` merged as #1037 (`6424fa43`) and `rooftop` as #1064
  (`e0224f92`), each after a delta review on the rebased head.
- The still-open nits (rooftop's keep-clear margin, `SIDE_MIN`, the ladder
  rail, the shared `places/pen.ts`, `towerX` when the tower is off, the
  lab README's bar-band claim, the lab chunk-size warning) moved to
  `wallpaper-rooftop-nits`.
- A bridge in the Nocturne harbor city stays in `wallpaper-places`
  ("Not started").
