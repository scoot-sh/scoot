---
title: "Lab: export re-raster at 1280x800, wallpaperBytes slot, bundle and asset gate edge cases"
status: "open"
area: "core"
priority: "low"
blocked: null
---

# Lab: export re-raster at 1280x800, wallpaperBytes slot, bundle and asset gate edge cases

Filed 2026-12-01 from the reviews of PR #1025 (the lab at `/lab/`, which
adds the export width and `lab/scripts/check-bundle.mjs`; items 1 and 3
apply once it merges). Serves
**daily-drive**: the hosted lab is where people design looks, and its export
should not refuse a scene or ship the wrong wallpaper.

## The gap

1. **1280x800 exports always re-rasterize.** The export WebP is 1920 wide at
   the output's aspect (1920x1200 at 1280x800), so `makeFile` cannot reuse
   the page's baked WebP and re-renders. Its cost check scales by
   1920x1200 / 1920x1080 ≈ 1.11, so a scene just under budget at 1080p can
   be refused on export at 1280x800 (`lab/src/design.ts`, `bundleOf`,
   `wallpaperFile`).
2. **`wallpaperBytes(slot)` ignores the slot for scene wallpapers.** Its
   scene branch calls `wallpaperFile(b.wallpaperFile.options)`, whose options
   carry no slot, so it renders slot A (the image branch does honor the
   slot). Latent: both call sites (`lab/src/editor/FilePanel.vue`) pass
   `"a"`, but `wallpaperBytes("b")` on a scene look would bundle A's
   wallpaper under B's name. **Done 2026-12-03** with the lab's Generate
   tab (`lab-wallpaper-generator-done.md`), which exports slot B:
   `wallpaperBytes` passes the slot, pinned by `lab/tests/generate.test.ts`
   ("exporting slot b").
3. **Bundle gate edge cases** (`lab/scripts/check-bundle.mjs`). It fails
   `data:image/<type>;base64,` plus 16 or more base64 characters. Two forms
   pass that Vite 8.4.0 never emits, so neither is a practical leak today:
   a non-base64 raster URL (`data:image/png,<percent-encoded bytes>`), and
   `?inline` of an extension Vite has no MIME type for, which becomes
   `data:application/octet-stream;base64,…`. `lab/README.md` says the gate
   fails "any image inlined as base64", which the second form contradicts.

## What to do

1. Bake the export at the output's own size, or let the cost check use the
   1080p budget for the reused scene; test both outputs.
2. Pass the slot through to `wallpaperFile`; test that slot B bundles B.
3. Either fail non-base64 raster data URLs and long
   `application/octet-stream` base64 payloads, with tests, or narrow the
   docs to what the gate catches.

## From the review of #1046 (CC0 asset intake)

#1046 merged as `bc3b3447`. None of these bites until the first mesh is
committed, but each would then fail or mislead at that PR. Serves
**daily-drive**: the scene3d props that use these meshes are look
wallpapers.

4. **The bundle gate will refuse the first real `.glb`.**
   `lab/scripts/check-bundle.mjs` allows only the page, notices, code,
   styles, fonts (`ALLOW`, line 51) and look wallpapers whose sha256 matches
   a `wallpaper.*` source (`WALLPAPER`, lines 52-53 and 94-95). Once the prop
   registry imports `lab/src/assets/index.ts` while an asset exists, Vite
   emits `assets/<name>-<hash>.glb` and the gate fails it as "not an allowed
   file". It fails loudly, so nothing ships by accident. Fix: allow
   `assets/*.glb` whose sha256 equals an entry's in
   `lab/assets/manifest.json`, the way wallpapers are matched, and test both
   a listed and an unlisted mesh.
5. **NOTICE wording.** The design-lab meshes paragraph in `NOTICE`
   (lines 78-85) says they "are design-lab inputs and are not shipped in any
   scoot binary". Once meshes exist it should add that the design lab served
   at `/lab/` may include them.
6. **`check-assets.mjs` skips the lab's own look scenes.** `sceneFiles()`
   (`lab/scripts/check-assets.mjs`, lines 28-38) scans
   `lab/src/scenes/*.scene.json` and `looks/*/wallpaper.scene.json`, but not
   `lab/src/looks/*/wallpaper.scene.json`, which `check-bundle.mjs` already
   treats as a look directory. No such file exists yet. Add it to the scan,
   with a test.

## Not in this ticket

Route (b), the local packaged lab (`packaging/local-design-lab`, filed
in #1025).
