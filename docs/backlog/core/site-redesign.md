---
title: "Restyle the docs site in the shared design language"
status: "open"
area: "core"
priority: "low"
blocked: null
---

# Restyle the docs site in the shared design language

Filed 2026-11-29 (user request). Scheduled after the unify, windows and
photograph-wallpaper work in `dev/handoff/2026-11-29-design-push.md`, so
the site picks up the final tokens. Do not start before then.

## Goal

The docs site (`site/`, Astro + Starlight at www.scoot.sh) looks like the
rest of scoot: the same colors, radii, spacing and surfaces as the lab and
the native apps, so site == lab == native.

## Options

1. **Keep Astro/Starlight and restyle it (recommended).** Generate one
   CSS-variables file from the looks (the same tokens the lab exports) and
   theme Starlight from it. Serve the Vue design lab as a prebuilt static
   app under `/lab` on the same domain, with its own build and path filter,
   linked from the nav. [design-lab-packaging](../resolved/design-lab-packaging-done.md)
   owns the `/lab` wiring (done: `nix/design-lab.nix`, served at `/lab/`); this entry owns the restyle and the shared token
   file.
   Astro can also mount Vue islands for live look demos inside doc pages.
2. **Merge both into one Vue / static Nuxt site.** One framework, but the
   content, the snippet gates (`test-snippets`, `check-md-links`, the
   llms.txt bundles) and the site CI would all have to be rebuilt, for no
   user-visible gain.
3. **Lab on a subdomain** (e.g. lab.scoot.sh). Fully decoupled builds and
   deploys, but a second hosting target, a second DNS record and
   cross-origin links, and the token file still has to be shared.

## Recommendation: option 1

- **Build time:** the lab builds in its own step and is copied into the
  site output, so a docs-only change does not rebuild the lab (or the PR
  states how much time it adds).
- **CI filters:** `ci.yml` already has separate `docs-site` and `lab`
  path filters. The deploy workflow (`docs-site-deploy.yml`) runs only on
  `site/**`, its Nix file and itself today, so it must also run on
  `lab/**`.
- **Hosting:** one domain and one deploy job, no CORS or second DNS record.
- **Shared tokens:** one generated file, checked in CI the way
  `lab/scripts/look-leaves.py --check` checks the app color files, so the
  site cannot drift from the looks.

## Acceptance

- Site, lab and a native screenshot side by side read as one product in
  afterglow and linen.
- The token file is generated, and CI fails when it is stale.
- Snippet gates, link checks and llms.txt bundles stay green.
- A lab-only change is deployed (the deploy workflow runs on `lab/**`).

## Progress

- 2026-12-01: not started. The `/lab` half is PR #1025
  (`design-lab-packaging`, open when this was written); this entry owns
  only the restyle and the shared token file. No branch exists for it.
  Start by reading how the lab exports tokens (`lab/src/tokens/`) and how
  `lab/scripts/look-leaves.py --check` gates the app color files; the
  site's current overrides are in `site/src/styles/custom.css`.
