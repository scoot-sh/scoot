---
title: "Scene variant sets: light/dark, time of day and season from one scene, with scootbg selection"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# Scene variant sets: light/dark, time of day and season from one scene, with scootbg selection

Filed 2026-12-01 from `scene-pipeline-capabilities` item 5. Serves **daily-drive**: one authored scene becomes a family (day, dusk, night, the light twin), and the default desktop follows the time of day. Research: `dev/design/art-research/research-pipeline.md` section 9 (branch `research/art-concepts`).

## Status

Design settled, no code. The branch `claude/scene-pipeline-lab-e9xu0v-variants` was created but holds nothing beyond main `0046ab4d`. The 2026-12-01 session stopped it at a deadline.

## Design (settled; build in this order, lab first)

**Lab spec** (`lab/src/wallpaper/spec.ts` + new `variants.ts`):
- Optional layer `id` (`^[a-z][a-z0-9-]{0,31}$`, unique per scene).
- `variants` (max 8): `{name, when: {scheme?: "dark"|"light", time?: "dawn"|"day"|"dusk"|"night", season?}, patch: {layers?: {<id>: params}, pin?, roles?: {role: role}, time?}}`. Use `scheme`, not `mode`: `[wallpaper] mode` already means fill/fit natively.
- The validator merges each variant over the normalized base and validates every merged spec. It refuses unknown ids and patches to `type`/`id`, and budgets the sum of raster costs (proposed `LIMITS.variantRaster = 34`). Role remaps touch only color/stops/colors params.
- `hashForm` strips `variants` and layer ids, so a spec without variants hashes as today.
- Top-level `time` preset:
  - At render, a palette transform from a fixed sun elevation per time (sky/horizon/glow/haze toward a night sky; sun roles toward `paper` at night; dawn/dusk warm toward `sun-low`).
  - At validation, a terrain3d layer with no `hour` gets #1031's hour (dawn/dusk → golden, night → blue). It does not move 2D subjects.
- One selection rule shared by lab and scootbg:
  - A variant matches when all its `when` conditions hold. Weights are scheme 1, time 2, season 4; the highest wins, else the base.
  - Two variants with an identical `when` are refused.
  - Shared JSON test cases are read by both the lab tests and the scootbg tests.

**Native:**
- `look.toml`: `[wallpaper.variant.<name>]` with `image` (bare file beside the base), `time?` and `scheme?`. Only at the top level, and only with a file base image.
- scoot-look render resolves each variant next to the base, and emits `scheme = <look polarity>` only when variants exist (otherwise every look's section fingerprint changes).
- Touches: scoot-look schema/validate/allowlist/render, scootctl apply, the lab's strict TOML port, the compositor's lenient `[wallpaper]` parser and layer validation, JSON, and scootbg `section.rs`. The parity test must require `look.toml` variants to match the scene JSON.
- **Light/dark source of truth: the active look's polarity**, rendered into the section. `scoot look auto` already switches looks by mode, and scootbg stays free of D-Bus and look state.
- **Time of day: fixed local clock times**, default dawn 06:00, day 08:00, dusk 18:00, night 20:00, overridable in a user-only `[wallpaper.times]`.
  - Not `sun`: a shareable look can't carry a location, and scoot-look in scootbg weighs against the lightest gate.
  - Zone from `scoot_rt::tz`. Move scootnotify's DST-safe `first_reach` into scoot-rt rather than copying it.
  - Season is lab-only (hemisphere needs a location); list it in `fidelity.ts`.
  - Open question: `merge_layer` in `crates/scoot/src/compositor/config.rs` merges `[wallpaper]` as one unit, so a user `[wallpaper]` holding only `times` needs an exception that keeps the look's section.
- **Timer:** one CLOCK_REALTIME timerfd, ABSTIME + CANCEL_ON_SET, armed only while time-based variants exist.
  - It gets a fixed poll slot with a placeholder, like the transition timer.
  - ECANCELED (suspend/resume, clock set) triggers re-evaluation, so 0 idle wakeups.
  - Do not use rotation's monotonic poll timeout: it misses suspend time.
- **Daemon:**
  - The selected variant's image is swapped in before put/recheck.
  - A timer fire steps like rotation, through the configured transition.
  - Switch only while the saved choice is still the section's, so `scootbg set` wins.
  - A missing variant file is one stat at selection; fall back to the base with a warning.
  - Tests use a debug-only clock offset knob (like `SCOOTBG_DEBUG_ROTATION_EVERY`).
- **Bake:** `wallpaper.<name>.webp` + `wallpaper.<name>.bake.json` on #1030's `manifest.cjs`.
- **Lab UI and tools:** a per-slot variant choice, a variant matrix panel, and `variant` on `lab_critique`, `lab_sweep` and `lab_compose_wallpaper`.
- **First shipped set:** afterglow base as day/dusk plus a `night` variant, judged by full-desktop screenshots (afterglow and linen), lab and native side by side.

Consider splitting into a lab PR and a native PR that land together (lab == native).

## Follow-ups (separate entries when built)

A sun-based schedule; native season.

## Not in this ticket

The per-output aspect matrix (`scene-aspect-matrix`), transitions (`wallpaper-transitions`).
