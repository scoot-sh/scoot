---
title: "Per-output aspect matrix: bake 16:9, 16:10, 21:9 and 9:16 per scene, scootbg picks the nearest"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# Per-output aspect matrix: bake 16:9, 16:10, 21:9 and 9:16 per scene, scootbg picks the nearest

Filed 2026-12-01 from `scene-pipeline-capabilities` item 6. Serves **daily-drive**: ultrawide, 16:10 and portrait outputs show a cover-crop of a 16:9 bake today, so the subject can land under a window or off-screen. Research: `dev/design/art-research/research-pipeline.md` section 10 (branch `research/art-concepts`).

## Status

Not started; no branch. The 2026-12-01 session ran out of time.

## What to do

- **Lab spec:** `outputs: {aspects: ["16:9", "16:10", "21:9", "9:16"], fit: "vertical" | "horizontal"}`, with optional per-aspect overrides through the variant patch mechanism (`when: {aspect}`, see `scene-variants`).
  - The design space already adapts its height to the aspect (`render.ts`), and anchors are relative (`anchors.ts`, #1036, including `open`, which is solved per output).
  - terrain3d keeps vertical FOV; add `fit: "horizontal"` for portrait.
- **Validator and critique:** run the keep-clear and one-window checks per aspect. `keepclear.ts` checks only 1920x1080 today, and pixel-sized subjects sit relatively higher on ultrawide.
- **Bake:** one size per aspect at about 1.33x common panels (2560x1440, 2560x1600, 3440x1440, 1440x2560). Name them `wallpaper.<aspect>.webp`, each with a manifest from #1030's `manifest.cjs`. Bake them in one page with warm programs, under #1057's `--max-ms`/`--max-mb`.
- **Native (same PR, lab == native):**
  - scootbg picks the nearest-aspect file per output.
  - It needs a look-format key listing the per-aspect images. This goes through the same five-stage path as `scene-variants`: scoot-look render → `scoot.toml` look layer → the compositor's `[wallpaper]` parser → JSON → `scootbg apply-config`.
  - Design both keys together so variants × aspects compose (e.g. `wallpaper.<variant>.<aspect>.webp`).
  - A missing aspect falls back to the base with cover, never an error.
- **Docs and screenshots:** a site page for the new key. Show full-desktop default screenshots on 16:9 and 21:9, in the lab and native, for afterglow and linen.

## Not in this ticket

Multi-output spanning (one wide frame split across monitors); variants (`scene-variants`).
