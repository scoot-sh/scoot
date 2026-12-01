---
title: "Wallpaper places: skyline, town, bridge, rooftop, street, observatory, diorama"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# Wallpaper places: skyline, town, bridge, rooftop, street, observatory, diorama

Filed 2026-12-01. Serves **daily-drive**: the default is the product, and the wallpaper is most of what a default desktop shows.

## The gap

The lab's only architecture is `building` (`pagoda`, `cabin`, `house`). No layer draws a city, a town, a bridge or a street, and nothing lights windows except Frostline's cabin glow. Research: `dev/design/art-research/research-places.md` on the `research/art-concepts` branch.

## What to do

SVG primitives in `lab/src/wallpaper/`, one PR each, in rank order:

1. A shared lit-window helper (palette-role light colors, per-building density, a `clusters` param for whole lit floors, one path per color), with `skyline`. The city is the headline: `skyline` ships as a look wallpaper, a full city (depth bands, a landmark tower at the subject third, rooftops, water reflections), and gains bridges and rooftops as items 3 and 4 land. An `archetype` param picks one of scoot's own invented cities (`harbor`, `rain` megacity, `desert`, old `riverside`, `alpine` town), each with a landmark tower designed for scoot from generic parametric parts. No real city or real landmark silhouette.
2. `town` (coastal, snow, hill), with a lighthouse beam that `water` reflects.
3. `bridge` (suspension, arch, viaduct).
4. `rooftop` (foreground roofs, a water tower, string bulbs).
5. `street`, whose vending machine sells capsules in the app colors, with no text or signage.
6. `observatory` on `building`, plus star `trails` on `stars`.
7. `diorama`, an isometric SVG parts kit.

Each has a schema, validator rules, a cost-model entry and agent tools; is deterministic from a seed; uses palette roles and per-look composition. Ship the strongest as look wallpapers.

## Status (2026-12-01, at the deadline)

- **Open, review-clean, waiting on CI** (verdicts posted on each PR):
  - #1029: lit-window helper plus `skyline` with five invented archetypes; Nocturne ships the harbor city, and the site previews are re-shot. Branch `claude/places-skyline-aen6ju`, head `b4045200`.
  - #1028: `observatory` plus star `trails`. Branch `claude/places-observatory-aen6ju`, head `4e71c8ba`.
- **Next:** merge whichever of #1029 and #1028 goes green first. The second one then needs a rebase: keep both sides' `__RENDERER__` digest lines and guard entries. After that it needs a delta review and CI.
- **Bridge (#1037) and rooftop (#1064):** merged; their nits are in `wallpaper-rooftop-nits`.
- **Not started:** `town`, `street`, `diorama`, and a bridge in the Nocturne city.

## Not in this ticket

- `city3d`, the 3D city on the scene3d layer (`wallpaper-city3d`).
- `trainwindow`: its window frame competes with the real windows on the desktop, so it suits a lock screen at most. Not planned.
- Any GL layer: 3D needs go to `scene3d` (`wallpaper-art-components`).
