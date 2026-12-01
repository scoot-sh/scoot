---
title: "city3d: a 3D city wallpaper on the scene3d layer"
status: "open"
area: "core"
priority: "medium"
blocked: "the general scene3d layer (wallpaper-art-components)"
---

# city3d: a 3D city wallpaper on the scene3d layer

Filed 2026-12-01. Serves **daily-drive**: the user wants to build a city, and a city is the headline wallpaper of this push. The default is the product, and the wallpaper is most of what a default desktop shows.

## The gap

The SVG `skyline` (`wallpaper-places`) draws a city in elevation: flat facades in depth bands. It cannot show streets receding to a vanishing point or towers foreshortened in perspective. `research-places.md` (idea 7, on the `research/art-concepts` branch) describes that image.

## What to do

Build it on the general `scene3d` GL layer once that lands (`wallpaper-art-components`, the art session). Do not add a GL layer of its own. Until then, the SVG city is the city.

Design it as scoot's own, from first principles, with code written from scratch. Copy nothing from any city generator. Model no real city and no real landmark: it uses the SVG skyline's invented archetypes and landmark parts.

- **Lots and massing.** A seeded block grid with streets. Towers get taller toward a center that `x` places (the composition's subject third), with one landmark tower there. Each tower is a stack of 1 to 4 tiers, each narrower than the one below, drawn as instanced boxes through scene3d's props.
- **Windows.** Computed per facade from integer hashes of (seed, building, floor, column), with no float sine hash. They follow the same rules as the SVG skyline's lit-window helper: per-building light color from palette roles, per-building density, a `clusters` param for whole lit floors, and unlit windows that keep a trace of light.
- **Lighting.** scene3d's own role materials and fog. Facades take `lit` on the sun side and fade into `fogColor` with distance.
- **Contract.** A schema, validator rules, a cost-model entry measured with raster-fuzz (fill and overdraw), agent tools through the catalog, and determinism checked with `gl-determinism.cjs`. Ship it as a look wallpaper if it beats the SVG city on the full default desktop.

## Not in this ticket

`trainwindow` (research idea 8): its window frame competes with the real windows on the desktop. Not planned.
