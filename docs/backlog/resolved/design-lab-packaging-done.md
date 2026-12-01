---
title: "Package the design lab (site /lab and/or local app)"
status: "resolved"
area: "resolved"
priority: null
blocked: null
resolved: "2026-12-01"
---

# Package the design lab

Filed 2026-11-29 (user request). Queued under "Later" in
`dev/handoff/2026-11-29-design-push.md`, after the unify and windows work so
the lab reflects the new defaults.

## Routes

- **(a) Static build on the docs site** at `/lab`: built in the site's CI
  with its own path filter, no secrets, and doubles as a public "try the looks" page.
- **(b) Packaged web app:** a Nix package, `scootctl lab` serving the static
  build locally, or a PWA, so users can design looks against their own
  config.

The two are not exclusive.

## Recommendation

Do **(a) first**. The lab is already a static Vite app, the site already has
a CI job and a deploy, and \`ci.yml\` already has a \`lab\` path filter and
job. The work is wiring the lab build into \`nix build .#docs-site\`. Offline
use after first load would need a service worker; it is not a requirement
for (a). (b) then reuses the same build output: `scootctl lab` only needs to
serve it and expose the user's look files, which is the part that needs
design (read-only vs writing back).

## Must not be public

Exclude from the build anything that should not ship: internal notes and
third-party reference assets (none are in \`lab/\` today, but comparison
images such as another product's screenshots must never be added to it). Check
`lab/` for such files before the first deploy and add a build-time check
that fails if one is bundled.

## Resolution (2026-12-01)

Route (a) landed: the lab is served at www.scoot.sh/lab/, linked from the
site's sidebar ("Looks > Design lab") and the Theming page.

- `nix/design-lab.nix` builds the static bundle in its own derivation (its
  own `fetchPnpmDeps` over `lab/pnpm-lock.yaml`, and a fileset of exactly
  what `vite build` reads: lab/ without tests, tools and Markdown, the
  shipped looks' `look.toml`/wallpapers, the example desktops and
  scootbar's `default-bar.toml`). `nix/docs-site.nix` copies it to
  `$out/lab/` after `astro build` (so Pagefind and llms.txt never see it)
  and before the gates (so `check-assets` checks its URLs).
- `lab/scripts/check-bundle.mjs` is the must-not-be-public gate: an
  allowlist (the page, `THIRD-PARTY-LICENSES.txt`, JS, CSS, fonts, and
  images byte-equal to a shipped `looks/*/wallpaper.*` or a lab proposal's
  `lab/src/looks/*/wallpaper.*`), with named reasons for `.md`, source
  maps, dotfiles and reference/research directories. Vite inlines only
  fonts, so an image imported as a URL is a file the gate sees; any image
  inlined as base64 into the page, JS or CSS (`data:image/<type>;base64,`
  with 16+ base64 characters, an `?inline` import, SVG included) fails it
  too.
  `lab/tests/bundle.test.ts` pins it both ways; a planted image failed the
  Nix build.
- `lab/vite-licenses.ts` writes `THIRD-PARTY-LICENSES.txt` from the module
  graph (three, vue, ui-sdk, smol-toml, the fontsource fonts).
- Audit of lab/ before the first deploy: no reference images, notes or
  third-party photos are bundled. The Unsplash test photos
  (`lab/photos.json`) are links the browser loads on request, never
  bundled; the `tests/fixtures/from-image/*.ppm` derived from retired
  Unsplash wallpapers stay out of the bundle (tests are not in the
  derivation's source).
- CI: a lab or look change now runs the docs-site job too; the deploy
  workflow runs on `lab/**`, `looks/**`, `crates/scootbar/default-bar.toml`
  and `nix/design-lab.nix`.

Route (b) is [local-design-lab](../packaging/local-design-lab.md).

