---
title: "Baked auth backdrop: scrim, clock glow and the display face"
status: "open"
area: "scootbar"
priority: "medium"
blocked: null
---

# Baked auth backdrop: scrim, clock glow and the display face

Filed 2026-12-01 from [scootui-input-components](scootui-input-components.md),
at the end of the session that built the lab auth kit (#1048) and the secret
buffer (#1040). Serves **daily-drive**: [scoot-lock-and-greeter](scoot-lock-and-greeter.md),
`scootlock` and [scootgreet](scootgreet.md) compose these widgets.

## What

- The scrim gradient (α 0.55 → 0.25 on dark looks, solved per look so every
  text measures ≥4.5:1) and the clock glow (alpha 51 dark / 28 light,
  1.3× the clock's width) baked once into scootbg's blurred lock picture
  (`lockblur::blurred_png`), not drawn per frame. This is the one
  `auth-backdrop` gap; the lab's CSS blur stays the `auth-backdrop-blur`
  approximation.
- The display face: a static "Inter Display" (or the closest optical size)
  file in the font set, since the glyph library cannot use the variable
  font's `opsz` axis. Today the clock uses Inter Light with tighter tracking.

## How

- Lab == native: the design source is the lab auth kit
  (`lab/src/scene/auth/*.vue`, tokens in `lab/src/tokens/auth.ts`, native
  twin `crates/scootui/src/surface/auth.rs`, brief
  `dev/research/input-components-2026-12/ux-brief.md`). Remove each
  `auth-*` gap in `lab/src/fidelity.ts` as native covers it, in the same PR.
- Follow the pattern #1061 set in `crates/scootui/src/entry/field.rs`: a
  pure state enum, paint into the caller's canvas from the tokens and the
  look, damage rects tested by painting real changes at fractional scales,
  0 allocations per paint (pinned with `count_allocations`), a redacted
  `Debug` for anything derived from a secret, goldens, and native preview
  PNGs posted beside the lab's.
- Reviews: scoot-reviewer plus, for anything touching auth text or
  secrets, a dedicated security pass; both posted as PR comments before
  merge.
