---
title: "Generative wallpaper styles: flat subject, duotone, line art, pixel art"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# Generative wallpaper styles: flat subject, duotone, line art, pixel art

Filed 2026-12-01. Serves **daily-drive**: the default is the product, and the wallpaper is most of what a default desktop shows.

## The gap

The lab's scene specs (`lab/src/wallpaper/`) draw layered landscapes, plus the `shader` and `terrain3d` WebGL layers from #1013. Four styles from the design push (handoff item 6, `dev/handoff/2026-11-29-design-push.md`) have no layer type: flat saturated backgrounds behind one subject, duotones, line art and outlines, and pixel art.

## What to do

New declarative scene layer types and styles next to `shader` and `terrain3d`: each with a JSON Schema entry, validator rules, a cost-model entry measured on SwiftShader, agent tools, and honoring the per-look `composition` (#1015). Ship a few scenes in `lab/src/scenes/`, baked to WebP.

## Not in this ticket

Wallpaper transitions (another session owns them). A native renderer (`native-scene-renderer`).
